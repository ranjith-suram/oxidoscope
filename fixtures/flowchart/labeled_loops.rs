// Nested loops with labeled `break`/`continue`, `while let`, and `loop` with `break value`.
//
// find_pair: 'outer: for → inner for → `continue 'outer` loops back to the OUTER head,
// `break 'outer` leaves both loops; the inner loop's "done" edge loops back to the outer head.

pub fn find_pair(rows: &[Vec<i32>], target: i32) -> Option<(usize, usize)> {
    let mut found = None;
    'outer: for (i, row) in rows.iter().enumerate() {
        for (j, &value) in row.iter().enumerate() {
            if value < 0 {
                continue 'outer;
            }
            if value == target {
                found = Some((i, j));
                break 'outer;
            }
        }
    }
    found
}

// `while let` exits on the "else" edge; `loop` exits only through `break value`.
pub fn drain(queue: &mut Queue) -> usize {
    let mut n = 0;
    while let Some(item) = queue.pop() {
        if item.is_marker() {
            break;
        }
        n += 1;
    }
    let extra = loop {
        match queue.try_next() {
            Ok(Some(_)) => n += 1,
            Ok(None) => break 0,
            Err(e) => break e.code(),
        }
    };
    n + extra
}
