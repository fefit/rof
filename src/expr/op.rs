use lazy_static::lazy_static;

use crate::types::{Byte, ByteList};

#[derive(Default, Debug)]
pub struct Operator {
  pub last: bool,
  pub rtl: bool,
  pub unary: bool,
  pub assign: bool,
  pub amiguity: bool,
  pub pair: bool,
  pub priority: u8,
  pub otype: OperatorType,
  pub symbols: ByteList,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatorType {
  #[default]
  Sequence,
  Addition,                // … + …
  Subtraction,             // … - …
  Multiplication,          // … * …
  Division,                // … / …
  Remainder,               // … % …
  Group,                   // ( …
  FunctionCall,            // (…
  ComputedMemberAccess,    // [ …
  MemberAccess,            // … . …
  OptionalChaining,        // … ?. …
  PostfixIncrement,        // … ++
  PrefixIncrement,         // ++ …
  PostfixDecrement,        // … --
  PrefixDecrement,         // -- …
  LogicNot,                // ! …
  BitNot,                  // ~ …
  UnaryPlus,               // + …
  UnaryNegation,           // - …
  Exponentiation,          // … ** …
  BitwiseLeftShift,        // … << …
  BitwiseRightShift,       // … >> …
  BitwiseUnsignRightShift, //  … >>> …
  LessThan,                // … < …
  LessThanOrEqual,         // … <= …
  GreaterThan,             // … > …
  GreaterThanOrEqual,      // … >= …
  Equality,                // … == …
  Inequality,              // … != …
  StrictEquality,          //	… === …
  StrictInequality,        // … !== …
  BitAnd,                  // … & …
  BitXor,                  // … ^ …
  BitOr,                   //… | …
  LogicAnd,                // … && …
  LogicOr,                 // … || …
  Pipeline,                // … |> …
  NullishCoalescing,       // … ?? …
  Assign,                  // … = …
  Conditional,             // … ? …
  Colon,                   // … ? … : …
  ForIn,                   // … in …
  Arrow,                   // … => …
}

lazy_static! {
  pub static ref OP_PAREN_FNCALL: Operator = {
    Operator {
      last: true,
      pair: true,
      symbols: b"(".to_vec(),
      priority: 17,
      otype: OperatorType::FunctionCall,
      ..Default::default()
    }
  };
  pub static ref OP_PAREN_GROUP: Operator = {
    Operator {
      last: true,
      pair: true,
      symbols: b"(".to_vec(),
      priority: 18,
      otype: OperatorType::Group,
      ..Default::default()
    }
  };
  pub static ref OP_IN:Operator = {
    Operator{
      last: true,
      symbols: b"in".to_vec(),
      priority: 9,
      otype: OperatorType::ForIn,
      ..Default::default()
    }
  };
  pub static ref OP_COLON: Operator = {
    Operator {
      last: true,
      rtl: true,
      symbols: b":".to_vec(),
      otype: OperatorType::Colon,
      priority: 2,
      ..Default::default()
    }
  };
  pub static ref OP_COMMA: Operator = {
    Operator {
      last: true,
      symbols: b",".to_vec(),
      otype: OperatorType::Sequence,
      priority: 1,
      ..Default::default()
    }
  };
  pub static ref OPERATORS: [Operator; 38] = {
    [
      Operator {
        last: true,
        symbols: b".".to_vec(),
        priority: 17,
        otype: OperatorType::MemberAccess,
        ..Default::default()
      },
      Operator {
        last: true,
        pair: true,
        symbols: b"[".to_vec(),
        priority: 17,
        otype: OperatorType::ComputedMemberAccess,
        ..Default::default()
      },
      Operator {
        last: false,
        unary: true,
        rtl: true,
        amiguity: true,
        otype: OperatorType::UnaryPlus,
        symbols: b"+".to_vec(),
        priority: 14,
        ..Default::default()
      },
      Operator {
        last: false,
        symbols: b"+".to_vec(),
        priority: 11,
        otype: OperatorType::Addition,
        ..Default::default()
      },
      Operator {
        last: true,
        assign: true,
        unary: true,
        rtl: true,
        amiguity: true,
        symbols: b"++".to_vec(),
        priority: 14,
        otype: OperatorType::PrefixIncrement,
        ..Default::default()
      },
      Operator {
        last: true,
        assign: true,
        unary: true,
        symbols: b"++".to_vec(),
        priority: 15,
        otype: OperatorType::PostfixIncrement,
        ..Default::default()
      },
      Operator {
        last: false,
        unary: true,
        rtl: true,
        amiguity: true,
        otype: OperatorType::UnaryNegation,
        symbols: b"-".to_vec(),
        priority: 14,
        ..Default::default()
      },
      Operator {
        last: false,
        symbols: b"-".to_vec(),
        priority: 11,
        otype: OperatorType::Subtraction,
        ..Default::default()
      },
      Operator {
        last: true,
        assign: true,
        unary: true,
        rtl: true,
        amiguity: true,
        symbols: b"--".to_vec(),
        priority: 14,
        otype: OperatorType::PrefixDecrement,
        ..Default::default()
      },
      Operator {
        last: true,
        assign: true,
        unary: true,
        symbols: b"--".to_vec(),
        priority: 15,
        otype: OperatorType::PostfixDecrement,
        ..Default::default()
      },
      Operator {
        last: false,
        symbols: b"*".to_vec(),
        priority: 12,
        otype: OperatorType::Multiplication,
        ..Default::default()
      },
      Operator {
        last: true,
        rtl: true,
        symbols: b"**".to_vec(),
        priority: 13,
        otype: OperatorType::Exponentiation,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"/".to_vec(),
        priority: 12,
        otype: OperatorType::Division,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"%".to_vec(),
        priority: 12,
        otype: OperatorType::Remainder,
        ..Default::default()
      },
      Operator {
        last: false,
        symbols: b"!".to_vec(),
        unary: true,
        rtl: true,
        otype: OperatorType::LogicNot,
        priority: 14,
        ..Default::default()
      },
      Operator {
        last: false,
        symbols: b"!=".to_vec(),
        priority: 8,
        otype: OperatorType::Inequality,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"!==".to_vec(),
        priority: 8,
        otype: OperatorType::StrictInequality,
        ..Default::default()
      },
      Operator {
        last: false,
        assign: true,
        rtl: true,
        symbols: b"=".to_vec(),
        otype: OperatorType::Assign,
        priority: 2,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"=>".to_vec(),
        priority: 2,
        rtl: true,
        otype: OperatorType::Arrow,
        ..Default::default()
      },
      Operator {
        last: false,
        symbols: b"==".to_vec(),
        priority: 8,
        otype: OperatorType::Equality,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"===".to_vec(),
        priority: 8,
        otype: OperatorType::StrictEquality,
        ..Default::default()
      },
      Operator {
        last: false,
        symbols: b">".to_vec(),
        otype: OperatorType::GreaterThan,
        priority: 9,
        ..Default::default()
      },
      Operator {
        last: false,
        symbols: b">>".to_vec(),
        priority: 10,
        otype: OperatorType::BitwiseRightShift,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b">=".to_vec(),
        priority: 9,
        otype: OperatorType::GreaterThanOrEqual,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b">>>".to_vec(),
        priority: 10,
        otype: OperatorType::BitwiseUnsignRightShift,
        ..Default::default()
      },
      // less than
      Operator {
        last: false,
        symbols: b"<".to_vec(),
        otype: OperatorType::LessThan,
        priority: 9,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"<<".to_vec(),
        priority: 10,
        otype: OperatorType::BitwiseLeftShift,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"<=".to_vec(),
        priority: 9,
        otype: OperatorType::LessThanOrEqual,
        ..Default::default()
      },
      // bitwise not
      Operator {
        last: true,
        unary: true,
        rtl: true,
        symbols: b"~".to_vec(),
        otype: OperatorType::BitNot,
        priority: 14,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"^".to_vec(),
        otype: OperatorType::BitXor,
        priority: 6,
        ..Default::default()
      },
      // bitwise/logical or
      Operator {
        last: false,
        symbols: b"|".to_vec(),
        otype: OperatorType::BitOr,
        priority: 5,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"||".to_vec(),
        otype: OperatorType::LogicOr,
        priority: 3,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"|>".to_vec(),
        otype: OperatorType::Pipeline,
        priority: 2,
        ..Default::default()
      },
      // bitwise/logical and
      Operator {
        last: false,
        symbols: b"&".to_vec(),
        otype: OperatorType::BitAnd,
        priority: 7,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"&&".to_vec(),
        otype: OperatorType::LogicAnd,
        priority: 4,
        ..Default::default()
      },
      Operator {
        last: false,
        rtl: true,
        symbols: b"?".to_vec(),
        otype: OperatorType::Conditional,
        priority: 2,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"?.".to_vec(),
        otype: OperatorType::OptionalChaining,
        priority: 17,
        ..Default::default()
      },
      Operator {
        last: true,
        symbols: b"??".to_vec(),
        otype: OperatorType::NullishCoalescing,
        priority:3,
        ..Default::default()
      },
    ]
  };
}

lazy_static! {
  static ref OP_FIRST_INDEX: [u8; 256] = {
    let mut table = [0xffu8; 256];
    for (idx, op) in OPERATORS.iter().enumerate() {
      let b = op.symbols[0] as usize;
      if table[b] == 0xff {
        table[b] = idx as u8;
      }
    }
    table
  };
}

pub fn find_operator_index(byte: Byte) -> Option<usize> {
  let idx = OP_FIRST_INDEX[byte as usize];
  if idx == 0xff {
    None
  } else {
    Some(idx as usize)
  }
}
