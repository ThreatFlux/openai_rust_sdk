"""Check the image scan gate without Docker, Trivy or a registry."""

import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import scan_image_platforms as SCAN

IMAGE = "ghcr.io/threatflux/example@sha256:" + "0" * 64
DIGESTS = {"amd64": "sha256:" + "a" * 64, "arm64": "sha256:" + "b" * 64}


def finding(severity="HIGH", fixed="2.0"):
    return {
        "VulnerabilityID": "CVE-2026-0001",
        "Severity": severity,
        "PkgName": "libexample",
        "InstalledVersion": "1.0",
        "FixedVersion": fixed,
    }


def index(*architectures):
    manifests = [
        {"digest": DIGESTS[name], "platform": {"os": "linux", "architecture": name}}
        for name in architectures
    ]
    manifests.append(
        {"digest": "sha256:" + "c" * 64, "platform": {"os": "unknown", "architecture": "unknown"}}
    )
    return {"manifests": manifests}


class ScanGateTests(unittest.TestCase):
    def gate(
        self,
        findings,
        *options,
        raw=None,
        broken=(),
        secrets=None,
        empty=(),
        platforms="linux/amd64,linux/arm64",
    ):
        """Run the gate against fake reports; return its code, output and reports."""
        self.scanned = []

        def fake_run(command, **_):
            if command[0] == "docker":
                return mock.Mock(stdout=json.dumps(raw or index("amd64", "arm64")))
            target = Path(command[command.index("--output") + 1])
            if command[1] == "convert":
                target.write_text("{}", encoding="utf-8")
                return mock.Mock(stdout="")
            architecture = command[command.index("--platform") + 1].split("/")[1]
            self.scanned.append(command[-1])
            if architecture in broken:
                raise SCAN.subprocess.CalledProcessError(1, command)
            report = {
                "ArtifactType": "container_image",
                "Results": [] if architecture in empty else [
                    {"Packages": [{}], "Vulnerabilities": findings.get(architecture)},
                    {"Target": "/app/config", "Secrets": (secrets or {}).get(architecture)},
                ],
            }
            target.write_text(json.dumps(report), encoding="utf-8")
            return mock.Mock(stdout="")

        output = io.StringIO()
        with tempfile.TemporaryDirectory() as directory:
            arguments = ["--platforms", platforms, "--source", "remote", "--output-dir", directory]
            with (
                mock.patch.object(SCAN.subprocess, "run", fake_run),
                contextlib.redirect_stdout(output),
            ):
                code = SCAN.main([*arguments, *options, IMAGE])
            reports = sorted(path.name for path in Path(directory).glob("*.sarif"))
        return code, output.getvalue(), reports

    def test_clean_platforms_pass_and_each_digest_is_scanned(self):
        code, _, reports = self.gate({})
        self.assertEqual(code, 0)
        self.assertEqual(
            self.scanned, [f"ghcr.io/threatflux/example@{DIGESTS[a]}" for a in ("amd64", "arm64")]
        )
        self.assertEqual(reports, ["trivy-amd64.sarif", "trivy-arm64.sarif"])

    def test_finding_only_on_arm64_fails_and_keeps_both_reports(self):
        code, output, reports = self.gate({"arm64": [finding()]})
        self.assertEqual(code, 1)
        self.assertIn("::error::linux/arm64: CVE-2026-0001 HIGH", output)
        self.assertNotIn("::error::linux/amd64", output)
        self.assertEqual(reports, ["trivy-amd64.sarif", "trivy-arm64.sarif"])

    def test_finding_only_on_amd64_still_scans_arm64(self):
        code, _, reports = self.gate({"amd64": [finding()]})
        self.assertEqual(code, 1)
        self.assertEqual(reports, ["trivy-amd64.sarif", "trivy-arm64.sarif"])

    def test_scan_error_on_one_platform_fails(self):
        code, output, reports = self.gate({}, broken=("arm64",))
        self.assertEqual(code, 1)
        self.assertIn("linux/arm64: the scan did not finish", output)
        self.assertEqual(reports, ["trivy-amd64.sarif"])

    def test_a_scan_that_recognized_nothing_fails(self):
        code, output, _ = self.gate({}, empty=("arm64",))
        self.assertEqual(code, 1)
        self.assertIn("linux/arm64: the scan did not finish: Trivy found no packages", output)

    def test_missing_platform_fails(self):
        code, output, _ = self.gate({}, raw=index("amd64"))
        self.assertEqual(code, 1)
        self.assertIn("expected one linux/arm64 manifest, found 0", output)

    def test_single_manifest_cannot_stand_in_for_two_platforms(self):
        single = {"config": {}, "layers": []}
        self.assertEqual(self.gate({}, raw=single)[0], 1)
        self.assertEqual(self.gate({}, raw=single, platforms="linux/amd64")[0], 0)
        self.assertEqual(self.scanned, [IMAGE])

    def test_every_severity_blocks_by_default(self):
        for severity in SCAN.SEVERITIES:
            self.assertEqual(self.gate({"amd64": [finding(severity, "")]})[0], 1)

    def test_fixable_only_lets_unfixed_and_lower_findings_pass(self):
        options = ("--severities", "HIGH,CRITICAL", "--fixable-only")
        self.assertEqual(
            self.gate({"arm64": [finding("HIGH", ""), finding("LOW")]}, *options)[0], 0
        )
        self.assertEqual(self.gate({"arm64": [finding("CRITICAL")]}, *options)[0], 1)

    def test_embedded_credential_fails_without_printing_it(self):
        secret = {"RuleID": "example-token", "Severity": "CRITICAL", "Match": "do-not-print"}
        code, output, _ = self.gate({}, "--fixable-only", secrets={"arm64": [secret]})
        self.assertEqual(code, 1)
        self.assertIn("linux/arm64: embedded credential in /app/config", output)
        self.assertNotIn("do-not-print", output)


if __name__ == "__main__":
    unittest.main()
