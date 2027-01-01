//! Time to index a library, open the index and search it, for `GM-IDX-1` and `GM-PERF-5`.
//!
//! usage: cargo run --release -p gm_index --example measure -- <folder> <index file>

use std::path::Path;
use std::time::Instant;

use gm_index::{IndexError, Library};

fn main() -> Result<(), IndexError> {
    let arguments: Vec<String> = std::env::args().collect();
    let [_, folder, file] = arguments.as_slice() else {
        eprintln!("usage: measure <folder> <index file>");
        return Ok(());
    };
    let (folder, file) = (Path::new(folder), Path::new(file));
    let timed = |what: &str, start: Instant| {
        println!("{what},{:.3}", start.elapsed().as_secs_f64());
    };
    println!("step,seconds");
    let start = Instant::now();
    let library = Library::scan(folder)?;
    timed("scan", start);
    let start = Instant::now();
    library.save(file)?;
    timed("save", start);
    let start = Instant::now();
    let updated = library.update(folder)?;
    timed("update without changes", start);
    let start = Instant::now();
    let opened = Library::open(file)?;
    timed("open", start);
    for query in ["gcd comm", "riemann", "a"] {
        let start = Instant::now();
        let found = opened.search(query, 50);
        timed(&format!("search {query:?} ({} shown)", found.len()), start);
    }
    println!("# {:?}", library.statistics());
    println!(
        "# an update without changes read {} files",
        updated.statistics().files_read
    );
    println!(
        "# index file: {} bytes",
        std::fs::metadata(file).map_or(0, |about| about.len())
    );
    Ok(())
}
