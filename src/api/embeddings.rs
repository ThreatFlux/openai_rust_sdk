//! # Embeddings API
//!
//! This module provides access to OpenAI's embeddings API for creating
//! vector representations of text.

use crate::api::base::HttpClient;
use crate::api::common::ApiClientConstructors;
use crate::error::{OpenAIError, Result};
use crate::http_post;
use crate::models::embeddings::{EmbeddingRequest, EmbeddingResponse};

/// Embeddings API client
pub struct EmbeddingsApi {
    /// HTTP client for making API requests
    http_client: HttpClient,
}

impl ApiClientConstructors for EmbeddingsApi {
    fn from_http_client(http_client: HttpClient) -> Self {
        Self { http_client }
    }
}

impl EmbeddingsApi {
    // Generate HTTP client methods using macro
    http_post!(create_embeddings, "/v1/embeddings", request: &EmbeddingRequest, EmbeddingResponse);

    /// Create embeddings for a single text input
    pub async fn embed_text(&self, model: &str, text: &str) -> Result<Vec<f32>> {
        let request = EmbeddingRequest::new(model, text);
        let response = self.create_embeddings(&request).await?;

        response
            .get_first_embedding()
            .filter(|vector| !vector.is_empty())
            .ok_or_else(|| OpenAIError::ParseError("No embedding returned".to_string()))
    }

    /// Create embeddings for multiple text inputs, in the same order.
    ///
    /// # Errors
    ///
    /// Besides failed requests, a reply without an embedding for each text is an error.
    pub async fn embed_texts(&self, model: &str, texts: Vec<String>) -> Result<Vec<Vec<f32>>> {
        let count = texts.len();
        let request = EmbeddingRequest::new_batch(model, texts);
        let mut response = self.create_embeddings(&request).await?;

        response.data.sort_by_key(|embedding| embedding.index);
        let embeddings = response.get_embeddings();
        let each_once = (0..).zip(&response.data).all(|(i, data)| data.index == i);
        let length = embeddings.first().map_or(0, Vec::len);
        let same_length = embeddings.iter().all(|vector| vector.len() == length);
        if embeddings.len() == count && each_once && same_length && (length > 0 || count == 0) {
            Ok(embeddings)
        } else {
            Err(OpenAIError::ParseError(format!(
                "The reply doesn't have one embedding, of the same length, for each of the {count} texts"
            )))
        }
    }

    /// Create embeddings with custom dimensions. One of another length is an error.
    pub async fn embed_with_dimensions(
        &self,
        model: &str,
        text: &str,
        dimensions: u32,
    ) -> Result<Vec<f32>> {
        let request = EmbeddingRequest::new(model, text).with_dimensions(dimensions);
        let response = self.create_embeddings(&request).await?;

        response
            .get_first_embedding()
            .filter(|vector| !vector.is_empty() && vector.len() == dimensions as usize)
            .ok_or_else(|| {
                OpenAIError::ParseError(format!("No embedding with {dimensions} dimensions"))
            })
    }

    /// Calculate cosine similarity between two vectors. It is 0.0 if they have different lengths or
    /// one holds only zeros.
    #[must_use]
    pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
        if a.len() != b.len() {
            return 0.0;
        }

        let dot_product: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

        if norm_a == 0.0 || norm_b == 0.0 {
            return 0.0;
        }

        dot_product / (norm_a * norm_b)
    }

    /// Calculate euclidean distance between two vectors, or `f32::MAX` if they have different
    /// lengths
    #[must_use]
    pub fn euclidean_distance(a: &[f32], b: &[f32]) -> f32 {
        if a.len() != b.len() {
            return f32::MAX;
        }

        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f32>()
            .sqrt()
    }

    /// Find the most similar text from a list based on cosine similarity.
    ///
    /// Returns its position in the list and the similarity.
    ///
    /// # Errors
    ///
    /// Besides failed requests, embeddings that can't be compared are an error, because they have
    /// different lengths or hold only zeros.
    pub async fn find_most_similar(
        &self,
        model: &str,
        query: &str,
        candidates: Vec<String>,
    ) -> Result<(usize, f32)> {
        if candidates.is_empty() {
            return Err(OpenAIError::InvalidRequest(
                "No candidates provided".to_string(),
            ));
        }

        // Get query embedding
        let query_embedding = self.embed_text(model, query).await?;

        // Get candidate embeddings
        let candidate_embeddings = self.embed_texts(model, candidates).await?;

        let is_zero = |vector: &[f32]| vector.iter().all(|x| *x == 0.0);
        if is_zero(&query_embedding)
            || candidate_embeddings
                .iter()
                .any(|vector| vector.len() != query_embedding.len() || is_zero(vector))
        {
            return Err(OpenAIError::ParseError(
                "The embeddings can't be compared".to_string(),
            ));
        }

        // Find most similar
        let mut best_index = 0;
        let mut best_similarity = f32::MIN;

        for (i, embedding) in candidate_embeddings.iter().enumerate() {
            let similarity = Self::cosine_similarity(&query_embedding, embedding);
            if similarity > best_similarity {
                best_similarity = similarity;
                best_index = i;
            }
        }

        Ok((best_index, best_similarity))
    }
}

/// Helper functions for working with embeddings
pub struct EmbeddingUtils;

impl EmbeddingUtils {
    /// Normalize a vector to unit length
    pub fn normalize(vector: &mut [f32]) {
        let norm: f32 = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            for x in vector.iter_mut() {
                *x /= norm;
            }
        }
    }

    /// The length of the embeddings, or `None` if there are none or they differ
    fn common_length(embeddings: &[Vec<f32>]) -> Option<usize> {
        let length = embeddings.first()?.len();
        let is_same = embeddings.iter().all(|vector| vector.len() == length);
        is_same.then_some(length)
    }

    /// Calculate the mean of multiple embeddings. It is empty if they have different lengths.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn mean_embedding(embeddings: &[Vec<f32>]) -> Vec<f32> {
        let Some(dim) = Self::common_length(embeddings) else {
            return Vec::new();
        };
        let mut mean = vec![0.0; dim];

        for embedding in embeddings {
            for (i, val) in embedding.iter().enumerate() {
                mean[i] += val;
            }
        }

        let count = embeddings.len() as f32;
        for val in &mut mean {
            *val /= count;
        }

        mean
    }

    /// Calculate weighted mean of embeddings. It is empty if they have different lengths, or not
    /// one weight each, and all zeros if the weights add up to 0.
    #[must_use]
    pub fn weighted_mean_embedding(embeddings: &[Vec<f32>], weights: &[f32]) -> Vec<f32> {
        let Some(dim) = Self::common_length(embeddings) else {
            return Vec::new();
        };
        if embeddings.len() != weights.len() {
            return Vec::new();
        }

        let mut weighted_mean = vec![0.0; dim];
        let total_weight: f32 = weights.iter().sum();

        if total_weight == 0.0 {
            return vec![0.0; dim];
        }

        for (embedding, weight) in embeddings.iter().zip(weights.iter()) {
            for (i, val) in embedding.iter().enumerate() {
                weighted_mean[i] += val * weight;
            }
        }

        for val in &mut weighted_mean {
            *val /= total_weight;
        }

        weighted_mean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cosine_similarity() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        assert_eq!(EmbeddingsApi::cosine_similarity(&a, &b), 1.0);

        let c = vec![0.0, 1.0, 0.0];
        assert_eq!(EmbeddingsApi::cosine_similarity(&a, &c), 0.0);

        let d = vec![-1.0, 0.0, 0.0];
        assert_eq!(EmbeddingsApi::cosine_similarity(&a, &d), -1.0);
    }

    #[test]
    fn test_euclidean_distance() {
        let a = vec![0.0, 0.0];
        let b = vec![3.0, 4.0];
        assert_eq!(EmbeddingsApi::euclidean_distance(&a, &b), 5.0);
    }

    #[test]
    fn test_normalize() {
        let mut vec = vec![3.0, 4.0];
        EmbeddingUtils::normalize(&mut vec);
        assert!((vec[0] - 0.6).abs() < 0.001);
        assert!((vec[1] - 0.8).abs() < 0.001);
    }

    #[test]
    fn test_mean_embedding() {
        let embeddings = vec![
            vec![1.0, 2.0, 3.0],
            vec![4.0, 5.0, 6.0],
            vec![7.0, 8.0, 9.0],
        ];
        let mean = EmbeddingUtils::mean_embedding(&embeddings);
        assert_eq!(mean, vec![4.0, 5.0, 6.0]);

        let weighted = EmbeddingUtils::weighted_mean_embedding(&embeddings, &[1.0, 0.0, 1.0]);
        assert_eq!(weighted, vec![4.0, 5.0, 6.0]);
        for different in [[vec![1.0], vec![1.0, 2.0]], [vec![1.0, 2.0], vec![1.0]]] {
            let empty: Vec<f32> = Vec::new();
            assert_eq!(EmbeddingUtils::mean_embedding(&different), empty);
            let weighted = EmbeddingUtils::weighted_mean_embedding(&different, &[1.0, 1.0]);
            assert_eq!(weighted, empty);
        }
    }
}
