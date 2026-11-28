// `unsafe` blocks become groups (styled as unsafe regions), including one inside a loop.
//
// copy_words: the unsafe block around `ptr::copy_nonoverlapping` is a group in the body;
// the second unsafe block holds a branch.

pub fn copy_words(dst: &mut [u32], src: &[u32]) -> usize {
    let n = dst.len().min(src.len());
    unsafe {
        ptr::copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr(), n);
    }
    for i in 0..n {
        unsafe {
            let p = dst.as_mut_ptr().add(i);
            if *p == 0 {
                *p = u32::MAX;
            }
        }
    }
    n
}
