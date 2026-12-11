#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fraction {
    pub num: i64,
    pub den: i64,
}

impl Fraction {
    pub const ZERO: Self = Self { num: 0, den: 1 };
    pub fn new(mut num: i64, mut den: i64) -> Self {
        if den < 0 {
            num = -num;
            den = -den;
        }
        if num == 0 {
            return Self::ZERO;
        }
        let divisor = gcd_i64(num, den);
        Self {
            num: num / divisor,
            den: den / divisor,
        }
    }

    pub const fn from_integer(value: i64) -> Self {
        Self { num: value, den: 1 }
    }

    pub fn subtract(self, other: Self) -> Self {
        Self::new(
            self.num * other.den - other.num * self.den,
            self.den * other.den,
        )
    }

    pub fn multiply(self, other: Self) -> Self {
        Self::new(self.num * other.num, self.den * other.den)
    }

    pub fn divide(self, other: Self) -> Self {
        Self::new(self.num * other.den, self.den * other.num)
    }
}

pub fn gcd_i64(mut left: i64, mut right: i64) -> i64 {
    left = left.abs();
    right = right.abs();
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left.max(1)
}

pub fn lcm_i64(left: i64, right: i64) -> i64 {
    if left == 0 || right == 0 {
        0
    } else {
        (left.abs() / gcd_i64(left, right)) * right.abs()
    }
}

pub fn gcd_u32(mut left: u32, mut right: u32) -> u32 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left.max(1)
}
