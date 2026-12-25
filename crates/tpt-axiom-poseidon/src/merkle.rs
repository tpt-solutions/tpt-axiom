//! A binary Merkle tree whose nodes are Poseidon two-to-one hashes.
//!
//! Leaves are field elements, used as given (no leaf prefixing or
//! domain separation). A tree over `n` leaves is padded with zero leaves to
//! the next power of two. A node's left child is the one with the smaller
//! index, so bit `i` of a leaf's index says whether, at level `i`, the
//! running value is the right child.

use ff::PrimeField;

use crate::Poseidon;

/// A binary Merkle tree over field-element leaves.
#[derive(Clone, Debug)]
pub struct MerkleTree<F: PrimeField> {
    poseidon: Poseidon<F>,
    /// The number of real (caller-supplied) leaves; the rest are padding.
    leaf_count: usize,
    /// `levels[0]` is the padded leaves; the last level is the root alone.
    levels: Vec<Vec<F>>,
}

/// An authentication path: the sibling at each level, bottom to top, and the
/// leaf's index (whose bits give the left/right direction at each level).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerkleProof<F> {
    /// The leaf's index in the (padded) leaf layer.
    pub index: usize,
    /// The sibling at each level, from the leaf level upward.
    pub siblings: Vec<F>,
}

impl<F: PrimeField> MerkleTree<F> {
    /// Builds the tree over `leaves`, padding with zeros to a power of two.
    ///
    /// # Panics
    /// Panics if `leaves` is empty.
    #[must_use]
    pub fn new(leaves: &[F]) -> Self {
        assert!(!leaves.is_empty(), "a Merkle tree needs at least one leaf");
        let poseidon = Poseidon::width3();
        let mut layer = leaves.to_vec();
        layer.resize(layer.len().next_power_of_two(), F::ZERO);
        let mut levels = vec![layer];
        while levels.last().is_some_and(|l| l.len() > 1) {
            let next: Vec<F> = levels
                .last()
                .map(|l| {
                    l.chunks(2)
                        .map(|pair| poseidon.hash2(pair[0], pair[1]))
                        .collect()
                })
                .unwrap_or_default();
            levels.push(next);
        }
        Self {
            poseidon,
            leaf_count: leaves.len(),
            levels,
        }
    }

    /// The number of levels above the leaves: the path length of a proof.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.levels.len() - 1
    }

    /// The root.
    #[must_use]
    pub fn root(&self) -> F {
        self.levels
            .last()
            .and_then(|l| l.first().copied())
            .unwrap_or(F::ZERO)
    }

    /// The real leaf at `index`, or `None` for an index that is only padding.
    #[must_use]
    pub fn leaf(&self, index: usize) -> Option<F> {
        (index < self.leaf_count).then(|| self.levels[0][index])
    }

    /// The authentication path for the leaf at `index`, or `None` if the
    /// index is beyond the real leaves.
    #[must_use]
    pub fn proof(&self, index: usize) -> Option<MerkleProof<F>> {
        if index >= self.leaf_count {
            return None;
        }
        let mut idx = index;
        let siblings = self
            .levels
            .iter()
            .take(self.depth())
            .map(|level| {
                let sibling = level[idx ^ 1];
                idx >>= 1;
                sibling
            })
            .collect();
        Some(MerkleProof { index, siblings })
    }

    /// The hash the tree uses for its internal nodes.
    #[must_use]
    pub const fn poseidon(&self) -> &Poseidon<F> {
        &self.poseidon
    }
}

impl<F: PrimeField> MerkleProof<F> {
    /// The root that `leaf` implies under this path.
    #[must_use]
    pub fn root_from(&self, poseidon: &Poseidon<F>, leaf: F) -> F {
        self.siblings
            .iter()
            .enumerate()
            .fold(leaf, |current, (level, &sibling)| {
                if (self.index >> level) & 1 == 1 {
                    poseidon.hash2(sibling, current)
                } else {
                    poseidon.hash2(current, sibling)
                }
            })
    }

    /// `true` when `leaf` at this path's index hashes up to `root`.
    #[must_use]
    pub fn verify(&self, poseidon: &Poseidon<F>, root: F, leaf: F) -> bool {
        self.root_from(poseidon, leaf) == root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halo2curves::bn256::Fr;

    fn leaves(n: u64) -> Vec<Fr> {
        (1..=n).map(Fr::from).collect()
    }

    #[test]
    fn every_leaf_has_a_proof_that_verifies() {
        let tree = MerkleTree::new(&leaves(5)); // pads to 8
        assert_eq!(tree.depth(), 3);
        for index in 0..5 {
            let proof = tree.proof(index).expect("real leaf");
            let leaf = tree.leaf(index).expect("leaf");
            assert!(
                proof.verify(tree.poseidon(), tree.root(), leaf),
                "leaf {index}"
            );
        }
    }

    #[test]
    fn a_wrong_leaf_or_root_or_index_fails() {
        let tree = MerkleTree::new(&leaves(8));
        let proof = tree.proof(3).expect("leaf 3");
        let leaf = tree.leaf(3).expect("leaf");
        let p = tree.poseidon();
        assert!(
            !proof.verify(p, tree.root(), Fr::from(999_u64)),
            "wrong leaf"
        );
        assert!(!proof.verify(p, Fr::from(1_u64), leaf), "wrong root");
        let moved = MerkleProof {
            index: 2,
            siblings: proof.siblings,
        };
        assert!(!moved.verify(p, tree.root(), leaf), "wrong direction bits");
    }

    #[test]
    fn a_single_leaf_tree_is_its_own_root() {
        let tree = MerkleTree::new(&[Fr::from(7_u64)]);
        assert_eq!(tree.depth(), 0);
        assert_eq!(tree.root(), Fr::from(7_u64));
        assert_eq!(tree.proof(0).expect("proof").siblings, Vec::<Fr>::new());
    }

    #[test]
    fn indices_past_the_real_leaves_have_no_proof() {
        let tree = MerkleTree::new(&leaves(3));
        assert!(tree.proof(3).is_none(), "index 3 is padding, not a leaf");
        assert!(tree.proof(4).is_none());
    }
}
