//! Where the parts of a picture go. Every result is made of integers and depends only on
//! the input, so the same graph gives the same scene on every computer (`GM-AUT-2`).

mod cluster;
mod layered;
mod order;

pub use cluster::{Cluster, ClusterId, Clusters, Link};
pub use layered::{Layout, Size, Spacing, layered};
