#!/usr/bin/env python3
"""Scan every platform of a container image and fail if any platform has a finding.

Each platform gets its own Trivy report (trivy-<arch>.json and .sarif), written
before the result is decided, so the reports can be uploaded when the gate fails.
A platform that is missing, or whose scan does not finish, also fails.
"""

import argparse
import json
from pathlib import Path

# Fixed argument lists without a shell.
import subprocess  # nosec B404
import sys

SEVERITIES = ("UNKNOWN", "LOW", "MEDIUM", "HIGH", "CRITICAL")
TIMEOUT = 1200


class ScanError(Exception):
    """A platform could not be scanned."""


def platform_reference(image, index, platform):
    """Return the reference of one platform's manifest inside a pushed image."""
    if "manifests" not in index:
        return image
    os_name, architecture = platform.split("/")[:2]
    digests = [
        entry["digest"]
        for entry in index["manifests"]
        if entry.get("platform", {}).get("os") == os_name
        and entry.get("platform", {}).get("architecture") == architecture
    ]
    if len(digests) != 1:
        raise ScanError(f"expected one {platform} manifest, found {len(digests)}")
    return f"{image.partition('@')[0]}@{digests[0]}"


def blocking_findings(report, severities, fixable_only):
    """List the findings in a Trivy JSON report that must stop the image."""
    found = []
    for result in report.get("Results") or []:
        for item in result.get("Vulnerabilities") or []:
            fixed = item.get("FixedVersion", "")
            if item["Severity"] in severities and (fixed or not fixable_only):
                found.append(
                    f"{item['VulnerabilityID']} {item['Severity']} {item['PkgName']} "
                    f"{item['InstalledVersion']} (fixed in {fixed or 'no version yet'})"
                )
        # Name only the file, never what matched. The uploaded report has the rule.
        if any(item["Severity"] in severities for item in result.get("Secrets") or []):
            found.append(f"embedded credential in {result['Target']}, see the uploaded report")
    return sorted(set(found))


def run(command):
    """Run a command, return its output and turn any failure into a ScanError."""
    try:
        # Arguments come from the workflow and are never parsed by a shell.
        # nosemgrep
        done = subprocess.run(  # nosec B603
            command, check=True, stdout=subprocess.PIPE, text=True, timeout=TIMEOUT
        )
    except (OSError, subprocess.SubprocessError) as error:
        raise ScanError(f"{command[0]} failed: {error}") from error
    return done.stdout


def scan(reference, platform, args):
    """Write one platform's reports and return the parsed JSON report."""
    base = Path(args.output_dir) / f"trivy-{platform.split('/')[1]}"
    report, sarif = f"{base}.json", f"{base}.sarif"
    run(
        ["trivy", "image", "--image-src", args.source, "--platform", platform]
        + ["--scanners", "vuln,secret", "--pkg-types", "os,library"]
        + ["--severity", args.severities, "--list-all-pkgs"]
        + ["--format", "json", "--output", report, reference]
    )
    run(["trivy", "convert", "--format", "sarif", "--output", sarif, report])
    parsed = json.loads(Path(report).read_text(encoding="utf-8"))
    if parsed.get("ArtifactType") != "container_image":
        raise ScanError("Trivy did not report a container image")
    return parsed


def scan_platforms(args):
    """Scan all platforms, even after one fails, and return whether all passed."""
    index = {}
    if args.source == "remote":
        inspect = ["docker", "buildx", "imagetools", "inspect", "--raw", args.image]
        index = json.loads(run(inspect))
    platforms = args.platforms.split(",")
    if len(platforms) > 1 and "manifests" not in index:
        raise ScanError(f"{args.image} holds one platform, expected {args.platforms}")
    passed = True
    for platform in platforms:
        try:
            reference = platform_reference(args.image, index, platform)
            report = scan(reference, platform, args)
            results = report.get("Results") or []
            packages = sum(len(result.get("Packages") or []) for result in results)
            if not packages:
                raise ScanError("Trivy found no packages, so nothing was checked")
            found = blocking_findings(report, args.severities.split(","), args.fixable_only)
        except (ScanError, ValueError) as error:
            print(f"::error::{platform}: the scan did not finish: {error}")
            passed = False
            continue
        print(f"{platform}: {packages} packages, {len(found)} blocking findings in {reference}")
        for finding in found:
            print(f"::error::{platform}: {finding}")
        passed = passed and not found
    return passed


def main(argv=None):
    """Parse the workflow's options and report through the exit code."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--platforms", required=True, help="such as linux/amd64,linux/arm64")
    parser.add_argument("--source", choices=("docker", "remote"), required=True)
    parser.add_argument(
        "--severities", default=",".join(SEVERITIES), help="severities to report and to fail on"
    )
    parser.add_argument(
        "--fixable-only", action="store_true", help="report vulnerabilities without a fix, but pass"
    )
    parser.add_argument("--output-dir", default=".")
    parser.add_argument("image")
    args = parser.parse_args(argv)
    try:
        return 0 if scan_platforms(args) else 1
    except (ScanError, ValueError) as error:
        print(f"::error::{error}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
