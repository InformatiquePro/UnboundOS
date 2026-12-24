use crate::{
    dimension::{Dim, Quantity},
    error::EvalError,
    lexer::Token,
    math_bridge,
    unit_parser::parse_unit_expression,
};

pub fn parse(tokens: &[Token]) -> Result<Quantity, EvalError> {
    if tokens.is_empty() {
        return Err(EvalError::EmptyExpression);
    }
    let mut parser = Parser {
        tokens,
        position: 0,
    };
    let quantity = parser.parse_sum()?;
    if parser.position != tokens.len() {
        return Err(EvalError::UnexpectedSyntax);
    }
    if quantity.value.is_finite() {
        Ok(quantity)
    } else {
        Err(EvalError::NonFiniteResult)
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    position: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn parse_sum(&mut self) -> Result<Quantity, EvalError> {
        let mut left = self.parse_product()?;
        loop {
            let error = match self.peek() {
                Some(Token::Plus) => EvalError::IncompatibleAddition,
                Some(Token::Minus) => EvalError::IncompatibleSubtraction,
                _ => break,
            };
            let subtract = matches!(self.peek(), Some(Token::Minus));
            self.position += 1;
            let right = self.parse_product()?;
            if left.dimension != right.dimension {
                return Err(error);
            }
            left.value = if subtract {
                math_bridge::subtract(left.value, right.value)?
            } else {
                math_bridge::add(left.value, right.value)?
            };
        }
        Ok(left)
    }

    fn parse_product(&mut self) -> Result<Quantity, EvalError> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(Token::Multiply) => {
                    self.position += 1;
                    let right = self.parse_unary()?;
                    left = multiply(left, right)?;
                }
                Some(Token::Divide) => {
                    self.position += 1;
                    let right = self.parse_unary()?;
                    left = Quantity {
                        value: math_bridge::divide(left.value, right.value)?,
                        dimension: left.dimension.divide(right.dimension),
                    };
                }
                Some(Token::Unit(_) | Token::LeftParenthesis) => {
                    left = multiply(left, self.parse_unary()?)?;
                }
                Some(Token::Number(_)) if left.dimension != Dim::NONE => {
                    let right = self.parse_unary()?;
                    if left.dimension != right.dimension {
                        return Err(EvalError::IncompatibleAdjacentQuantities);
                    }
                    left.value = math_bridge::add(left.value, right.value)?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Quantity, EvalError> {
        match self.peek().cloned() {
            Some(Token::Minus) => {
                self.position += 1;
                if let (Some(Token::Number(number)), Some(Token::Unit(unit))) = (
                    self.tokens.get(self.position).cloned(),
                    self.tokens.get(self.position + 1).cloned(),
                ) {
                    if parse_unit_expression(&unit)?.offset != 0.0 {
                        self.position += 1;
                        return self.quantity_from_number(math_bridge::subtract(0.0, number)?);
                    }
                }
                let mut quantity = self.parse_unary()?;
                quantity.value = math_bridge::subtract(0.0, quantity.value)?;
                Ok(quantity)
            }
            Some(Token::Plus) => {
                self.position += 1;
                self.parse_unary()
            }
            _ => {
                let quantity = self.parse_primary()?;
                self.apply_power(quantity)
            }
        }
    }

    fn parse_primary(&mut self) -> Result<Quantity, EvalError> {
        match self.peek().cloned() {
            Some(Token::Number(number)) => {
                self.position += 1;
                self.quantity_from_number(number)
            }
            Some(Token::Unit(unit)) => {
                self.position += 1;
                quantity_with_unit(1.0, &unit)
            }
            Some(Token::LeftParenthesis) => {
                self.position += 1;
                let inner = self.parse_sum()?;
                if !matches!(self.peek(), Some(Token::RightParenthesis)) {
                    return Err(EvalError::UnclosedParenthesis);
                }
                self.position += 1;
                if let Some(Token::Unit(unit)) = self.peek().cloned() {
                    self.position += 1;
                    let parsed = parse_unit_expression(&unit)?;
                    if parsed.offset != 0.0 {
                        return Err(EvalError::NonComposableTemperature);
                    }
                    return Ok(Quantity {
                        value: math_bridge::multiply(inner.value, parsed.factor)?,
                        dimension: inner.dimension.multiply(parsed.dimension),
                    });
                }
                Ok(inner)
            }
            _ => Err(EvalError::InvalidExpression),
        }
    }

    fn quantity_from_number(&mut self, number: f64) -> Result<Quantity, EvalError> {
        if let Some(Token::Unit(unit)) = self.peek().cloned() {
            self.position += 1;
            quantity_with_unit(number, &unit)
        } else {
            Ok(Quantity {
                value: number,
                dimension: Dim::NONE,
            })
        }
    }

    fn apply_power(&mut self, mut quantity: Quantity) -> Result<Quantity, EvalError> {
        if !matches!(self.peek(), Some(Token::Power)) {
            return Ok(quantity);
        }
        self.position += 1;
        let exponent = self.parse_integer_exponent()?;
        quantity.value = math_bridge::power(quantity.value, exponent).map_err(|error| {
            if quantity.value == 0.0 && exponent < 0 {
                EvalError::DivisionByZero
            } else {
                error
            }
        })?;
        quantity.dimension = quantity.dimension.power(exponent);
        Ok(quantity)
    }

    fn parse_integer_exponent(&mut self) -> Result<i8, EvalError> {
        let parenthesized = matches!(self.peek(), Some(Token::LeftParenthesis));
        if parenthesized {
            self.position += 1;
        }
        let sign = match self.peek() {
            Some(Token::Minus) => {
                self.position += 1;
                -1.0
            }
            Some(Token::Plus) => {
                self.position += 1;
                1.0
            }
            _ => 1.0,
        };
        let Some(Token::Number(number)) = self.peek().cloned() else {
            return Err(EvalError::InvalidExponent);
        };
        self.position += 1;
        let signed = number * sign;
        if !signed.is_finite() || !(-127.0..=127.0).contains(&signed) {
            return Err(EvalError::InvalidExponent);
        }
        let exponent = signed as i8;
        if f64::from(exponent) != signed {
            return Err(EvalError::InvalidExponent);
        }
        if parenthesized {
            if !matches!(self.peek(), Some(Token::RightParenthesis)) {
                return Err(EvalError::InvalidExponent);
            }
            self.position += 1;
        }
        Ok(exponent)
    }
}

fn quantity_with_unit(number: f64, unit: &str) -> Result<Quantity, EvalError> {
    let parsed = parse_unit_expression(unit)?;
    Ok(Quantity {
        value: math_bridge::add(math_bridge::multiply(number, parsed.factor)?, parsed.offset)?,
        dimension: parsed.dimension,
    })
}

fn multiply(left: Quantity, right: Quantity) -> Result<Quantity, EvalError> {
    Ok(Quantity {
        value: math_bridge::multiply(left.value, right.value)?,
        dimension: left.dimension.multiply(right.dimension),
    })
}
