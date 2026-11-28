// `match` as a state machine: arms with guards, arms that return, arms that do nothing, and
// a large match that C3 collapses when the chart is over budget.
//
// step: match state → one edge per arm (labeled with the pattern and guard).
// "Done => return" goes straight to Exit; "_ => {}" falls through to the join.

pub fn step(state: State, input: u8) -> Option<State> {
    let next = match state {
        State::Start if input == b'{' => State::Object,
        State::Start => State::Value,
        State::Object => {
            log_object();
            State::Key
        }
        State::Done => return None,
        _ => state,
    };
    Some(next)
}

// 12 arms, several sharing a body: C3 groups identical bodies, then folds the rest.
pub fn token_name(t: Token) -> &'static str {
    match t {
        Token::LBrace => "punct",
        Token::RBrace => "punct",
        Token::LBracket => "punct",
        Token::RBracket => "punct",
        Token::Colon => "punct",
        Token::Comma => "punct",
        Token::True => "literal",
        Token::False => "literal",
        Token::Null => "literal",
        Token::Number(_) => "number",
        Token::String(_) => "string",
        Token::Eof => unreachable!("eof is never named"),
    }
}
