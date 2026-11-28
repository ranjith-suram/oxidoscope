//! Every item kind the file map shows.
use std::fmt;

pub const LIMIT: usize = 8;
static GREETING: &str = "héllo 🦀";

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    x: i32,
    y: i32,
}

pub enum Shape {
    Circle(f64),
    Rect { w: f64, h: f64 },
}

union Bits {
    int: u32,
    float: f32,
}

pub type Result<T> = std::result::Result<T, Error>;

pub trait Area {
    const SIDES: u32;
    fn area(&self) -> f64;
}

impl Area for Shape {
    const SIDES: u32 = 0;
    fn area(&self) -> f64 {
        0.0
    }
}

impl Shape {
    pub const fn unit() -> Self {
        Shape::Circle(1.0)
    }
    pub async fn load() {}
    unsafe fn raw(&self) {}
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

impl<T: Clone> From<Vec<T>> for Wrapper<T> {
    fn from(v: Vec<T>) -> Self {
        Wrapper(v)
    }
}

macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
}

thread_local! {
    static COUNTER: u32 = 0;
}

pub mod geometry {
    pub fn origin() -> super::Point {
        super::Point { x: 0, y: 0 }
    }

    mod inner {
        pub(crate) struct Hidden;
    }
}

mod external;

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {}

    #[tokio::test]
    async fn it_works_async() {}
}
