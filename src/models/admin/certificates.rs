//! Mutual TLS certificates

use crate::models::wire::{reply, request};

reply! {
    /// A certificate for mutual TLS
    AdminCertificate {
        /// `certificate`, `organization.certificate` or `organization.project.certificate`
        object: String,
        /// Certificate ID
        id: String,
        /// Name
        name: Option<String>,
        /// Unix time in seconds when the certificate was uploaded
        created_at: u64,
        /// Validity and, when asked for, the content
        certificate_details: CertificateDetails,
        /// Whether the certificate is active in the scope it was listed for.
        /// Left out when a single certificate is read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        active: Option<bool>,
    }
}

reply! {
    /// Validity and content of a certificate
    CertificateDetails {
        /// Unix time in seconds from which the certificate is valid
        #[serde(skip_serializing_if = "Option::is_none")]
        valid_at: Option<u64>,
        /// Unix time in seconds when the certificate expires
        #[serde(skip_serializing_if = "Option::is_none")]
        expires_at: Option<u64>,
        /// PEM content, only if the request asked to include it
        #[serde(skip_serializing_if = "Option::is_none")]
        content: Option<String>,
    }
}

request! {
    /// Upload a certificate
    UploadCertificateRequest {
        required {
            /// PEM content
            certificate: String,
        }
        optional {
            /// Name
            name: String => with_name,
        }
    }
}

request! {
    /// Rename a certificate
    UpdateCertificateRequest {
        required {
            /// New name
            name: String,
        }
    }
}

request! {
    /// Certificates to activate or deactivate, 1 to 10 of them
    ToggleCertificatesRequest {
        required {
            /// Certificate IDs
            certificate_ids: Vec<String>,
        }
    }
}

reply! {
    /// The certificates that were activated or deactivated
    CertificateActivation {
        /// The kind of change, such as `organization.certificate.activation`
        object: String,
        /// The changed certificates
        data: Vec<AdminCertificate>,
    }
}
