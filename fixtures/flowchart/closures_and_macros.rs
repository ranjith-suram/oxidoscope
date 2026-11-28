// Iterator chains (C2), closures (opaque), statement macros, an unknown macro (note), and
// panics: `unwrap` badge, explicit `panic!` with an edge to the Panic terminal.
//
// summarize: `items.iter() → filter → map → collect` as one label; the closure's own
// `return` does not create an edge; `assert!` and `.unwrap()` get a ⚠ badge; `panic!` ends
// the path at "panic".

pub fn summarize(items: &[Item], limit: usize) -> Summary {
    assert!(limit > 0, "limit must be positive");
    let names: Vec<String> = items
        .iter()
        .filter(|i| i.visible)
        .map(|i| {
            if i.name.is_empty() {
                return "<unnamed>".to_owned();
            }
            i.name.clone()
        })
        .collect();
    println!("{} names", names.len());
    let first = names.first().cloned().unwrap();
    if names.len() > limit {
        panic!("too many names: {}", names.len());
    }
    my_trace!(first, names);
    Summary { first, names }
}
