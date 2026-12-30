//! Reproducible file listing and recursive search benchmark.
//! Run with: `cargo run -p kiba-core --release --example bench`

use ahash::{AHashMap, AHashSet};
use kiba_core::{SearchOptions, SortColumn, build_tree_rows, search_recursive_dir};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn main() {
    let root = PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/tmp".into()))
        .join(format!(".cache/kiba-bench-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create bench dir");
    let fixture = Fixture(root);

    println!("kiba-core benchmark (11 warm-cache runs, median):");
    for n in [100usize, 1_000, 10_000] {
        let d = fixture.0.join(n.to_string());
        fs::create_dir(&d).unwrap();
        for i in 0..n {
            fs::write(d.join(format!("nota-{i}.txt")), b"acid").unwrap();
        }

        let mut list = Vec::with_capacity(11);
        let mut search = Vec::with_capacity(11);
        for _ in 0..11 {
            let t = Instant::now();
            let rows = build_tree_rows(
                &d,
                &AHashSet::new(),
                false,
                SortColumn::Name,
                false,
                true,
                "",
                &AHashMap::new(),
            )
            .unwrap();
            list.push(t.elapsed());
            assert_eq!(rows.len(), n);
            drop(rows);

            let t = Instant::now();
            let (hits, err) = search_recursive_dir(
                &d,
                "nota",
                SearchOptions::default(),
                |_| {},
                &AtomicBool::new(false),
            );
            search.push(t.elapsed());
            assert_eq!(hits.len(), n);
            assert_eq!(err, 0);
        }
        list.sort();
        search.sort();
        println!(
            "  {n:>6} itens · listagem {:>8.2?} · busca {:>8.2?}",
            list[5], search[5]
        );
    }
}
