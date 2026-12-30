//! Hybrid merge + ranking for session search.
#![allow(missing_docs, clippy::missing_panics_doc)]

use std::collections::HashMap;

use uuid::Uuid;

use crate::store::SearchHit;

/// Merge lexical and semantic hits into one best-first list, at most one hit
/// per session. Lexical weights (4.0..0.5) and semantic scores ([0,1]) share
/// one scale; higher wins, ties prefer lexical (it carries highlights).
/// Input order is preserved for equal scores (stable sort), and the list is
/// bounded to `limit` plus whether more sessions matched.
#[must_use]
pub fn merge_ranked(
    lexical: Vec<SearchHit>,
    semantic: Vec<SearchHit>,
    limit: usize,
) -> (Vec<SearchHit>, bool) {
    let mut order: Vec<Uuid> = Vec::new();
    let mut best: HashMap<Uuid, SearchHit> = HashMap::new();
    for hit in lexical.into_iter().chain(semantic) {
        match best.get_mut(&hit.session_id) {
            None => {
                order.push(hit.session_id);
                best.insert(hit.session_id, hit);
            }
            Some(existing) => {
                let replace = match hit.score.total_cmp(&existing.score) {
                    std::cmp::Ordering::Greater => true,
                    std::cmp::Ordering::Equal => hit.kind != "semantic",
                    std::cmp::Ordering::Less => false,
                };
                if replace {
                    *existing = hit;
                }
            }
        }
    }
    let mut hits: Vec<SearchHit> = order
        .into_iter()
        .filter_map(|session_id| best.remove(&session_id))
        .collect();
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    let has_more = hits.len() > limit;
    hits.truncate(limit);
    (hits, has_more)
}

/// Cosine similarity in `[-1, 1]`; `0.0` when either vector is empty.
#[must_use]
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let (dot, na, nb) =
        a[..n]
            .iter()
            .zip(&b[..n])
            .fold((0.0_f64, 0.0_f64, 0.0_f64), |(d, x, y), (u, v)| {
                (
                    d + f64::from(*u) * f64::from(*v),
                    x + f64::from(*u) * f64::from(*u),
                    y + f64::from(*v) * f64::from(*v),
                )
            });
    let denom = na.sqrt() * nb.sqrt();
    if denom == 0.0 {
        0.0
    } else {
        (dot / denom).clamp(-1.0, 1.0)
    }
}

/// pgvector normalization `(2 - cosine_distance) / 2` mapped to `[0, 1]`.
#[must_use]
pub fn semantic_score(a: &[f32], b: &[f32]) -> f64 {
    f64::midpoint(1.0, cosine_similarity(a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(session_id: Uuid, kind: &str, score: f64) -> SearchHit {
        SearchHit {
            session_id,
            title: None,
            excerpt: String::new(),
            kind: kind.to_string(),
            score,
        }
    }

    #[test]
    fn merge_dedupes_sessions_keeping_the_better_score() {
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        let lexical = vec![hit(a, "prompt", 3.0), hit(b, "response", 2.0)];
        let semantic = vec![hit(a, "semantic", 0.9), hit(b, "semantic", 0.95)];
        let (merged, more) = merge_ranked(lexical, semantic, 10);
        assert!(!more);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].session_id, a);
        assert_eq!(merged[0].kind, "prompt");
        assert_eq!(merged[1].session_id, b);
        assert_eq!(merged[1].kind, "response");
        assert_eq!(merged[1].score, 2.0);
    }

    #[test]
    fn merge_ranks_semantic_above_lexical_when_score_is_higher() {
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        let lexical = vec![hit(a, "tool-result", 0.5)];
        let semantic = vec![hit(b, "semantic", 0.97)];
        let (merged, _) = merge_ranked(lexical, semantic, 10);
        assert_eq!(merged[0].session_id, b);
        assert_eq!(merged[1].session_id, a);
    }

    #[test]
    fn merge_reports_has_more_beyond_limit() {
        let sessions: Vec<Uuid> = (0..3).map(Uuid::from_u128).collect();
        let lexical = sessions
            .iter()
            .map(|s| hit(*s, "prompt", 3.0))
            .collect::<Vec<_>>();
        let (merged, more) = merge_ranked(lexical, Vec::new(), 2);
        assert_eq!(merged.len(), 2);
        assert!(more);
    }

    #[test]
    fn cosine_identical_is_one_and_orthogonal_is_zero() {
        let a = vec![1.0_f32, 0.0, 0.0];
        let b = vec![0.0_f32, 1.0, 0.0];
        assert!((cosine_similarity(&a, &a) - 1.0).abs() < 1e-9);
        assert!(cosine_similarity(&a, &b).abs() < 1e-9);
        assert!(cosine_similarity(&[], &[]).abs() < 1e-9);
        assert!((semantic_score(&a, &a) - 1.0).abs() < 1e-9);
        assert!((semantic_score(&a, &b) - 0.5).abs() < 1e-9);
    }
}
