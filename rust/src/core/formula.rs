//! Maths expressions and chemical formulas: finding them in running text and saying them.
//!
//! The scanner claims a span only on clear evidence (a relation sign, a superscript, a root, a known compound ...), so that
//! scores, product codes and ranges keep their ordinary readings.

#![forbid(unsafe_code)]

/// What a formula is said with: a word of the sentence language, a number, or a pause.
pub enum Say {
    Words(String),
    Number(String),
    Letters(String),
    Pause,
}

const ELEMENTS: &str = "H He Li Be B C N O F Ne Na Mg Al Si P S Cl Ar K Ca Sc Ti V Cr Mn Fe Co Ni Cu Zn Ga Ge As Se Br Kr \
Rb Sr Y Zr Nb Mo Tc Ru Rh Pd Ag Cd In Sn Sb Te I Xe Cs Ba La Ce Pr Nd Pm Sm Eu Gd Tb Dy Ho Er Tm Yb Lu Hf Ta W Re Os Ir Pt Au \
Hg Tl Pb Bi Po At Rn Fr Ra Ac Th Pa U Np Pu Am Cm Bk Cf Es Fm Md No Lr Rf Db Sg Bh Hs Mt Ds Rg Cn Nh Fl Mc Lv Ts Og";
/// Compounds written without any digit: too close to ordinary words to be found by grammar alone.
const PLAIN_COMPOUNDS: &[&str] = &[
    "NaCl", "KCl", "HCl", "NaOH", "KOH", "HBr", "NaF", "NaBr", "NaI", "KI", "KBr", "CaO", "MgO",
    "CuO", "ZnO", "FeO", "BaO", "AgCl", "AgBr", "CuS", "FeS", "ZnS", "HgO", "PbO", "SiC", "NaH",
    "LiOH",
];
/// Ions that may be written with a plain `+` or `-`.
const PLAIN_IONS: &[&str] = &[
    "Na+", "H+", "Li+", "Ag+", "OH-", "Cl-", "Br-", "NH4+", "H3O+", "Ca2+", "Mg2+", "Ba2+", "Cu2+",
    "Zn2+", "Fe2+", "Fe3+", "Al3+", "Pb2+",
];
/// Two-letter product and business shorthands that happen to parse as element symbols.
const NOT_COMPOUNDS: &[&str] = &["B2B", "B2C", "C2C", "C2B", "P2P", "O2O", "H2H"];
const DIATOMIC: &[&str] = &["H", "O", "N", "F", "Cl", "Br", "I"];
const FUNCTIONS: &[&str] = &["sin", "cos", "tan", "cot", "log", "ln", "lim", "max", "min"];
/// Unit letters that may follow a number without a space.
const UNITS: &[&str] = &[
    "g", "kg", "mg", "k", "K", "m", "cm", "mm", "km", "l", "ml", "h", "s", "G", "GB", "M", "W",
    "V", "A", "tr",
];
const RELATIONS: &str = "=<>≤≥≠≈≡∈∉⊂⊆⇒⇔→";
const OPERATORS: &str = "+-−*×÷/·±∓^∪∩∝⊥∥";
const PREFIXES: &str = "√∛∑∏∫∂∀∃∠¬";
/// The longest formula read as one span.
const MAX_FORMULA_BYTES: usize = 512;

fn superscript(c: char) -> Option<char> {
    "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻ⁿ"
        .chars()
        .position(|x| x == c)
        .and_then(|i| "0123456789+-n".chars().nth(i))
}

fn subscript(c: char) -> Option<char> {
    "₀₁₂₃₄₅₆₇₈₉"
        .chars()
        .position(|x| x == c)
        .and_then(|i| "0123456789".chars().nth(i))
}

fn is_greek(c: char) -> bool {
    ('α'..='ω').contains(&c) || ('Α'..='Ω').contains(&c)
}

fn is_element(s: &str) -> bool {
    ELEMENTS.split_whitespace().any(|e| e == s)
}

/// Whether a span may stop here: at the end, before a space or before a pause mark.
fn boundary(rest: &str) -> bool {
    let mut it = rest.chars();
    match it.next() {
        None => true,
        Some(c) if c.is_whitespace() => true,
        Some(',' | ';' | ':' | '?' | ')' | '"' | '”') => true,
        Some('.' | '!') => it.next().is_none_or(char::is_whitespace),
        _ => false,
    }
}

// -- chemistry ------------------------------------------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Part {
    Element(String),
    Count(String),
    Open,
    Close,
    Hydrate,
    Charge(String),
    Sign(char),
}

/// Reads a formula from the start of `text`: its parts and the bytes used.
fn chem_parts(text: &str) -> Option<(Vec<Part>, usize)> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let at = |i: usize| chars.get(i).map(|&(_, c)| c);
    let mut parts = Vec::new();
    let (mut i, mut depth) = (0usize, 0i32);
    // a leading coefficient, or a count written as digits / subscripts
    let digits = |i: &mut usize| -> Option<String> {
        let mut out = String::new();
        while let Some(c) = at(*i) {
            match subscript(c).or_else(|| c.is_ascii_digit().then_some(c)) {
                Some(d) => out.push(d),
                None => break,
            }
            *i += 1;
        }
        (!out.is_empty()).then_some(out)
    };
    if let Some(n) = digits(&mut i) {
        parts.push(Part::Count(n));
    }
    let mut elements = 0;
    while let Some(c) = at(i) {
        if c == '(' {
            depth += 1;
            parts.push(Part::Open);
            i += 1;
        } else if c == ')' && depth > 0 {
            depth -= 1;
            parts.push(Part::Close);
            i += 1;
            if let Some(n) = digits(&mut i) {
                parts.push(Part::Count(n));
            }
        } else if c.is_ascii_uppercase() {
            let two: String = [Some(c), at(i + 1).filter(char::is_ascii_lowercase)]
                .into_iter()
                .flatten()
                .collect();
            let symbol = if two.len() == 2 && is_element(&two) {
                two
            } else {
                c.to_string()
            };
            if !is_element(&symbol) {
                return None;
            }
            i += symbol.len();
            elements += 1;
            parts.push(Part::Element(symbol));
            if let Some(n) = digits(&mut i) {
                parts.push(Part::Count(n));
            }
        } else if (c == '·' || c == '.')
            && elements > 0
            && at(i + 1).is_some_and(|n| n.is_ascii_digit() || n == 'H')
        {
            parts.push(Part::Hydrate);
            i += 1;
            if let Some(n) = digits(&mut i) {
                parts.push(Part::Count(n));
            }
        } else {
            break;
        }
    }
    if elements == 0 || depth != 0 {
        return None;
    }
    let mut charge = String::new();
    while let Some(c) = at(i).and_then(superscript) {
        charge.push(c);
        i += 1;
    }
    if !charge.is_empty() {
        parts.push(Part::Charge(charge));
    } else if let Some(sign @ ('+' | '-')) = at(i) {
        let end = chars.get(i + 1).map_or(text.len(), |&(b, _)| b);
        if PLAIN_IONS.contains(&&text[..end]) && boundary(&text[end..]) {
            parts.push(Part::Sign(sign));
            i += 1;
        }
    }
    Some((parts, chars.get(i).map_or(text.len(), |&(b, _)| b)))
}

fn accept_chem(formula: &str, parts: &[Part]) -> bool {
    let body = formula.trim_start_matches(|c: char| c.is_ascii_digit());
    if PLAIN_COMPOUNDS.contains(&body) {
        return true;
    }
    if NOT_COMPOUNDS.contains(&body.trim_matches(['(', ')'])) {
        return false;
    }
    if parts.iter().any(|p| matches!(p, Part::Sign(_))) {
        return true;
    }
    let elements: Vec<&str> = parts
        .iter()
        .filter_map(|p| match p {
            Part::Element(e) => Some(e.as_str()),
            _ => None,
        })
        .collect();
    // counts that follow an element or a bracket (not the leading coefficient)
    let counts: Vec<&str> = parts
        .windows(2)
        .filter_map(|w| match (&w[0], &w[1]) {
            (Part::Element(_) | Part::Close, Part::Count(n)) => Some(n.as_str()),
            _ => None,
        })
        .collect();
    if counts
        .iter()
        .any(|n| *n == "0" || *n == "1" || n.starts_with('0'))
    {
        return false; // chemistry never writes these: H1N1, U10
    }
    let has_subscript = formula.chars().any(|c| subscript(c).is_some());
    let charged = parts
        .iter()
        .any(|p| matches!(p, Part::Charge(c) if c.ends_with(['+', '-'])));
    if has_subscript || charged {
        return true;
    }
    if elements.len() == 1 {
        return DIATOMIC.contains(&elements[0])
            && counts.iter().any(|n| *n == "2" || *n == "3")
            && elements[0] != "F";
    }
    if counts.is_empty() {
        return false;
    }
    if parts.contains(&Part::Open) || elements.iter().any(|e| e.len() == 2) {
        return true;
    }
    // all one-letter symbols: only the common non-metals, so that model names (PS5, VF8, IP68) are left alone
    elements
        .iter()
        .all(|e| ["C", "H", "O", "N", "S", "P", "K"].contains(e))
        && elements.iter().any(|e| *e == "H" || *e == "O")
}

fn scan_chem(rest: &str) -> Option<usize> {
    if let Some(after) = rest.strip_prefix("pH")
        && !after.chars().next().is_some_and(char::is_alphanumeric)
    {
        return Some(2);
    }
    let (parts, end) = chem_parts(rest)?;
    (boundary_chem(&rest[end..]) && accept_chem(&rest[..end], &parts)).then_some(end)
}

fn boundary_chem(rest: &str) -> bool {
    boundary(rest) || rest.starts_with(['+', '=', '→', '⇌', '↑', '↓'])
}

/// Chemical element symbols are said letter by letter.
pub fn say_chem(text: &str) -> Vec<Say> {
    if text == "pH" {
        return vec![Say::Letters("ph".into())];
    }
    let Some((parts, _)) = chem_parts(text) else {
        return Vec::new();
    };
    let parts = parts.into_iter().flat_map(|p| match p {
        Part::Charge(c) if c.len() > 1 => {
            let digits: String = c.chars().filter(char::is_ascii_digit).collect();
            vec![Part::Count(digits), Part::Charge(c)]
        }
        other => vec![other],
    });
    parts
        .map(|p| match p {
            Part::Element(e) => Say::Letters(e.to_lowercase()),
            Part::Count(n) => Say::Number(n),
            Part::Open | Part::Close | Part::Hydrate => Say::Pause,
            Part::Charge(c) => Say::Words(if c.ends_with('-') { "trừ" } else { "cộng" }.into()),
            Part::Sign(c) => Say::Words(if c == '-' { "trừ" } else { "cộng" }.into()),
        })
        .collect()
}

// -- maths ----------------------------------------------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Token {
    Number(String),
    Name(String),
    Super(String),
    Sub(String),
    Op(char),
    Open,
    Close,
    Bar,
    Factorial,
    Prime,
    Percent,
    Degree,
    Comma,
}

/// The token at the start of `rest` and its length in bytes.
fn token(rest: &str) -> Option<(Token, usize)> {
    let c = rest.chars().next()?;
    let one = c.len_utf8();
    let run = |f: &dyn Fn(char) -> bool| rest.find(|c| !f(c)).unwrap_or(rest.len());
    if c.is_ascii_digit() {
        let mut end = run(&|c| c.is_ascii_digit());
        while matches!(rest[end..].chars().next(), Some('.' | ','))
            && rest[end + 1..].starts_with(|c: char| c.is_ascii_digit())
        {
            end += 1 + rest[end + 1..]
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len() - end - 1);
        }
        return Some((Token::Number(rest[..end].into()), end));
    }
    if c.is_ascii_alphabetic() {
        let end = run(&|c| c.is_ascii_alphabetic());
        return Some((Token::Name(rest[..end].into()), end));
    }
    if is_greek(c) {
        return Some((Token::Name(c.to_string()), one));
    }
    if superscript(c).is_some() {
        let end = run(&|c| superscript(c).is_some());
        return Some((
            Token::Super(rest[..end].chars().filter_map(superscript).collect()),
            end,
        ));
    }
    if subscript(c).is_some() {
        let end = run(&|c| subscript(c).is_some());
        return Some((
            Token::Sub(rest[..end].chars().filter_map(subscript).collect()),
            end,
        ));
    }
    for (arrow, op) in [
        ("->", '→'),
        ("=>", '⇒'),
        (">=", '≥'),
        ("<=", '≤'),
        ("!=", '≠'),
    ] {
        if rest.starts_with(arrow) {
            return Some((Token::Op(op), 2));
        }
    }
    let token = match c {
        '(' | '[' => Token::Open,
        ')' | ']' => Token::Close,
        '|' => Token::Bar,
        '!' => Token::Factorial,
        '\'' | '′' => Token::Prime,
        '%' => Token::Percent,
        '°' => Token::Degree,
        ',' => Token::Comma,
        '∞' => Token::Name("∞".into()),
        c if RELATIONS.contains(c) || OPERATORS.contains(c) || PREFIXES.contains(c) => Token::Op(c),
        _ => return None,
    };
    Some((token, one))
}

fn relation(t: &Token) -> bool {
    matches!(t, Token::Op(c) if RELATIONS.contains(*c))
}

fn operator(t: &Token) -> bool {
    matches!(t, Token::Op(c) if RELATIONS.contains(*c) || OPERATORS.contains(*c))
}

fn operand_end(t: &Token) -> bool {
    matches!(
        t,
        Token::Number(_)
            | Token::Name(_)
            | Token::Super(_)
            | Token::Sub(_)
            | Token::Close
            | Token::Bar
            | Token::Factorial
            | Token::Percent
            | Token::Degree
    )
}

/// Tokens of the longest expression at the start of `rest`, with the byte end of each.
fn expression(rest: &str) -> Vec<(Token, usize)> {
    let mut out: Vec<(Token, usize)> = Vec::new();
    let (mut pos, mut depth, mut bars) = (0usize, 0i32, 0u32);
    loop {
        let spaces = rest[pos..].len() - rest[pos..].trim_start_matches(' ').len();
        let start = pos + spaces;
        let Some((t, len)) = token(&rest[start..]) else {
            break;
        };
        let previous = out.last().map(|(t, _)| t);
        let after_operand = previous.is_some_and(operand_end);
        match &t {
            Token::Name(n) => {
                let short = n.chars().count() == 1 || FUNCTIONS.contains(&n.as_str());
                // `4ac`, `2x`, `dx`: a few letters glued to a number or following an integral
                let glued = spaces == 0
                    && matches!(previous, Some(Token::Number(_)))
                    && n.len() <= 3
                    && n.chars().all(|c| c.is_ascii_lowercase());
                let differential = n.len() == 2
                    && n.starts_with('d')
                    && out.iter().any(|(t, _)| *t == Token::Op('∫'));
                if !(short || glued || differential) {
                    break;
                }
                // two operands side by side with a space are two words of the sentence, not a product
                let call =
                    matches!(previous, Some(Token::Name(p)) if FUNCTIONS.contains(&p.as_str()));
                let big = out
                    .iter()
                    .any(|(t, _)| matches!(t, Token::Op('∫' | '∑' | '∏')));
                if spaces > 0 && after_operand && !call && !big {
                    break;
                }
            }
            Token::Number(_)
                if spaces > 0
                    && after_operand
                    && !matches!(previous, Some(Token::Name(p)) if FUNCTIONS.contains(&p.as_str())) =>
            {
                break;
            }
            Token::Super(_)
            | Token::Sub(_)
            | Token::Factorial
            | Token::Prime
            | Token::Percent
            | Token::Degree
                if spaces > 0 =>
            {
                break;
            }
            Token::Super(_)
            | Token::Sub(_)
            | Token::Factorial
            | Token::Prime
            | Token::Percent
            | Token::Degree
                if previous.is_none() =>
            {
                break;
            }
            Token::Factorial if !after_operand || !boundary_factorial(&rest[start + len..]) => {
                break;
            }
            Token::Open => depth += 1,
            Token::Close if depth == 0 => break,
            Token::Close => depth -= 1,
            Token::Bar => bars += 1,
            // a comma belongs to the expression only inside brackets: f(x, y)
            Token::Comma if depth == 0 => break,
            _ => {}
        }
        pos = start + len;
        out.push((t, pos));
    }
    // drop what dangles at the end
    while out.last().is_some_and(|(t, _)| {
        operator(t) || matches!(t, Token::Open | Token::Comma) || matches!(t, Token::Op(_))
    }) || (bars % 2 == 1 && out.last().is_some_and(|(t, _)| *t == Token::Bar))
    {
        if out.pop().is_some_and(|(t, _)| t == Token::Bar) {
            bars -= 1;
        }
    }
    out
}

fn boundary_factorial(rest: &str) -> bool {
    boundary(rest) || rest.starts_with(['=', '+', '-', '*', '×', '/'])
}

/// `50m²`, `3 cm³`: a measured quantity, which the unit tables read.
fn is_measure(tokens: &[(Token, usize)]) -> bool {
    let unit = |n: &str| ["m", "cm", "mm", "km", "dm"].contains(&n);
    matches!(tokens, [(Token::Number(_), _), (Token::Name(n), _), rest @ ..]
        if unit(n) && matches!(rest, [] | [(Token::Super(_), _)] | [(Token::Number(_), _)]))
}

fn is_math(rest: &str, tokens: &[(Token, usize)]) -> bool {
    if is_measure(tokens) {
        return false;
    }
    // `900g+`, `20k+`: a quantity with its unit, not a sum of letters
    let quantity = tokens.windows(2).any(|w| {
        matches!((&w[0].0, &w[1].0), (Token::Number(_), Token::Name(n)) if UNITS.contains(&n.as_str()) && rest[w[0].1..w[1].1] == *n)
    });
    if quantity && !tokens.iter().any(|(t, _)| relation(t)) {
        return false;
    }
    let has = |f: &dyn Fn(&Token) -> bool| tokens.iter().any(|(t, _)| f(t));
    let operand = has(&|t| matches!(t, Token::Number(_) | Token::Name(_)));
    if !operand {
        return false;
    }
    let letter = has(
        &|t| matches!(t, Token::Name(n) if n.chars().count() == 1 || FUNCTIONS.contains(&n.as_str())),
    );
    let number = has(&|t| matches!(t, Token::Number(_)));
    // a relation with a left side
    let related = tokens
        .iter()
        .enumerate()
        .any(|(i, (t, _))| i > 0 && relation(t));
    let raised =
        has(&|t| matches!(t, Token::Super(_) | Token::Sub(_) | Token::Op('^'))) && tokens.len() > 1;
    let rooted =
        has(&|t| matches!(t, Token::Op(c) if PREFIXES.contains(*c) || *c == '±' || *c == '∓'));
    let factorial = number
        && tokens
            .windows(2)
            .any(|w| w[0].0 == Token::Factorial && operator(&w[1].0));
    let absolute = tokens.first().is_some_and(|(t, _)| *t == Token::Bar)
        && tokens.iter().filter(|(t, _)| *t == Token::Bar).count() == 2;
    let prime = tokens.windows(3).any(|w| matches!((&w[0].0, &w[1].0, &w[2].0), (Token::Name(n), Token::Prime, Token::Open) if n.chars().count() == 1));
    // `a + b`: letters joined by a plus or times sign that sits between two operands
    let summed = letter
        && tokens.windows(3).any(|w| {
            operand_end(&w[0].0)
                && matches!(w[1].0, Token::Op('+' | '×' | '·'))
                && matches!(w[2].0, Token::Name(_) | Token::Number(_) | Token::Open)
        });
    // a function of something: sin(30°), f(x)
    let applied = matches!(tokens, [(Token::Name(n), a), (Token::Open, b), ..]
        if (FUNCTIONS.contains(&n.as_str()) && *b <= a + 2) || ((n == "f" || n == "g") && *b == a + 1));
    let end = tokens.last().map_or(0, |(_, e)| *e);
    boundary(&rest[end..])
        && (related || raised || rooted || factorial || absolute || prime || summed || applied)
}

/// The formula at byte `pos` of `text`, if any: (byte end, `"chem"` or `"math"`).
pub fn scan(text: &str, pos: usize) -> Option<(usize, &'static str)> {
    // The scanner asks at every position: looking at the whole rest each time would make long inputs quadratic.
    let mut stop = text.len().min(pos + MAX_FORMULA_BYTES);
    while !text.is_char_boundary(stop) {
        stop -= 1;
    }
    let rest = &text[pos..stop];
    let first = rest.chars().next()?;
    let previous = text[..pos].chars().next_back();
    if previous.is_some_and(|c| {
        c.is_alphanumeric() || matches!(c, '_' | '/' | '.' | ',' | ':' | '-' | '#' | '@')
    }) {
        return None;
    }
    if !(first.is_ascii_alphanumeric()
        || matches!(first, '(' | '|' | '-' | '−')
        || is_greek(first)
        || subscript(first).is_some()
        || PREFIXES.contains(first)
        || first == '±')
    {
        return None;
    }
    // units with a power and no number: m/s, m/s², km/h is left to the unit tables
    for unit in ["m/s²", "m/s2", "m/s^2", "m/s"] {
        if rest.starts_with(unit) && boundary(&rest[unit.len()..]) {
            return Some((pos + unit.len(), "math"));
        }
    }
    let tokens = expression(rest);
    let chem = scan_chem(rest);
    let math_end = if is_math(rest, &tokens) {
        tokens.last().map(|(_, e)| *e)
    } else {
        None
    };
    match (chem, math_end) {
        (Some(c), Some(m)) if c >= m => Some((pos + c, "chem")),
        (_, Some(m)) if chem_parts(rest).is_none_or(|(p, c)| !accept_chem(&rest[..c], &p)) => {
            Some((pos + m, "math"))
        }
        (Some(c), _) => Some((pos + c, "chem")),
        _ => None,
    }
}

fn power(exponent: &str) -> Vec<Say> {
    match exponent {
        "2" => vec![Say::Words("bình phương".into())],
        "3" => vec![Say::Words("lập phương".into())],
        "+" => vec![Say::Words("cộng".into())],
        "-" => vec![Say::Words("trừ".into())],
        "n" => vec![Say::Words("mũ".into()), Say::Letters("n".into())],
        e => match e.strip_prefix('-') {
            Some(rest) => vec![Say::Words("mũ trừ".into()), Say::Number(rest.into())],
            None => vec![
                Say::Words("mũ".into()),
                Say::Number(e.trim_start_matches('+').into()),
            ],
        },
    }
}

fn symbol_name(c: char) -> &'static str {
    match c {
        '=' | '≡' => "bằng",
        '<' => "nhỏ hơn",
        '>' => "lớn hơn",
        '≤' => "nhỏ hơn hoặc bằng",
        '≥' => "lớn hơn hoặc bằng",
        '≠' => "khác",
        '≈' => "xấp xỉ",
        '∈' => "thuộc",
        '∉' => "không thuộc",
        '⊂' | '⊆' => "là tập con của",
        '→' => "đến",
        '⇒' => "suy ra",
        '⇔' => "tương đương",
        '+' => "cộng",
        '-' | '−' => "trừ",
        '*' | '×' | '·' => "nhân",
        '÷' => "chia",
        '±' => "cộng trừ",
        '∓' => "trừ cộng",
        '^' => "mũ",
        '∪' => "hợp",
        '∩' => "giao",
        '∝' => "tỷ lệ với",
        '⊥' => "vuông góc với",
        '∥' => "song song với",
        '√' => "căn bậc hai",
        '∛' => "căn bậc ba",
        '∑' => "xích ma",
        '∏' => "tích",
        '∫' => "tích phân",
        '∂' => "đạo hàm riêng",
        '∀' => "với mọi",
        '∃' => "tồn tại",
        '∠' => "góc",
        '¬' => "phủ định",
        _ => "",
    }
}

fn greek_name(c: char) -> Option<&'static str> {
    Some(match c.to_lowercase().next()? {
        'α' => "an pha",
        'β' => "bê ta",
        'γ' => "gam ma",
        'δ' => "đen ta",
        'ε' => "ép xi lon",
        'θ' => "thê ta",
        'λ' => "lam đa",
        'μ' => "muy",
        'π' => "pi",
        'ρ' => "rô",
        'σ' => "xích ma",
        'τ' => "tô",
        'φ' => "phi",
        'ω' => "ô mê ga",
        _ => return None,
    })
}

pub fn say_math(text: &str) -> Vec<Say> {
    if let Some(rest) = text.strip_prefix("m/s") {
        let square = if rest.is_empty() {
            ""
        } else {
            " bình phương"
        };
        return vec![Say::Words(format!("mét trên giây{square}"))];
    }
    let tokens: Vec<Token> = expression(text).into_iter().map(|(t, _)| t).collect();
    let mut out = Vec::new();
    let mut in_bars = false;
    for (i, t) in tokens.iter().enumerate() {
        let previous = i.checked_sub(1).map(|j| &tokens[j]);
        let next = tokens.get(i + 1);
        match t {
            // `3.10^8`: a dot before a power of ten is a product
            Token::Number(n)
                if n.ends_with(".10") && matches!(next, Some(Token::Op('^') | Token::Super(_))) =>
            {
                out.push(Say::Number(n.trim_end_matches(".10").into()));
                out.push(Say::Words("nhân mười".into()));
            }
            Token::Number(n) => out.push(Say::Number(n.clone())),
            Token::Name(n) if FUNCTIONS.contains(&n.as_str()) => {
                let name = match n.as_str() {
                    "cos" => "cốt",
                    "tan" => "tang",
                    "cot" => "cô tang",
                    "ln" => "lờ nờ",
                    other => other,
                };
                out.push(Say::Words(name.into()));
            }
            Token::Name(n) => match n.chars().next() {
                Some('∞') => out.push(Say::Words("vô cùng".into())),
                Some(c) if is_greek(c) => out.push(match greek_name(c) {
                    Some(name) => Say::Words(name.into()),
                    None => Say::Words(n.clone()),
                }),
                _ => out.push(Say::Letters(n.to_lowercase())),
            },
            Token::Super(e) => out.extend(power(e)),
            Token::Sub(n) => {
                if matches!(previous, Some(Token::Name(p)) if p == "log") {
                    out.push(Say::Words("cơ số".into()));
                    out.push(Say::Number(n.clone()));
                    out.push(Say::Words("của".into()));
                } else {
                    out.push(Say::Number(n.clone()));
                }
            }
            Token::Op('-' | '−') if !previous.is_some_and(operand_end) => {
                out.push(Say::Words("âm".into()))
            }
            Token::Op('/') => {
                let numbers = matches!(
                    (previous, next),
                    (Some(Token::Number(_)), Some(Token::Number(_)))
                );
                out.push(Say::Words(if numbers { "phần" } else { "trên" }.into()));
            }
            Token::Op(c) => out.push(Say::Words(symbol_name(*c).into())),
            Token::Open => {
                // f(x) is "f of x"; other brackets are a short pause
                if matches!(previous, Some(Token::Name(p)) if p == "f" || p == "g")
                    || matches!(previous, Some(Token::Prime))
                {
                    out.push(Say::Words("của".into()));
                } else if previous.is_some()
                    && !matches!(previous, Some(Token::Name(p)) if FUNCTIONS.contains(&p.as_str()))
                {
                    out.push(Say::Pause);
                }
            }
            Token::Close => {
                if next.is_some() {
                    out.push(Say::Pause);
                }
            }
            Token::Bar => {
                if !in_bars {
                    out.push(Say::Words("giá trị tuyệt đối của".into()));
                }
                in_bars = !in_bars;
            }
            Token::Factorial => out.push(Say::Words("giai thừa".into())),
            Token::Prime => out.push(Say::Words("phẩy".into())),
            Token::Percent => out.push(Say::Words("phần trăm".into())),
            Token::Degree => out.push(Say::Words("độ".into())),
            Token::Comma => out.push(Say::Pause),
        }
    }
    out
}

/// The name of a letter as read in a formula (school reading, not the spelling used for acronyms).
pub fn letter_vi(c: char) -> Option<&'static str> {
    Some(match c {
        'a' => "a",
        'b' => "bê",
        'c' => "xê",
        'd' => "đê",
        'e' => "e",
        'f' => "ép",
        'g' => "gờ",
        'h' => "hát",
        'i' => "i",
        'j' => "gi",
        'k' => "ca",
        'l' => "lờ",
        'm' => "mờ",
        'n' => "nờ",
        'o' => "ô",
        'p' => "pê",
        'q' => "quy",
        'r' => "rờ",
        's' => "ét",
        't' => "tê",
        'u' => "u",
        'v' => "vê",
        'w' => "vê kép",
        'x' => "ích",
        'y' => "y",
        'z' => "dét",
        _ => return None,
    })
}

/// Chemical symbols: `P` is "phê", the rest as in maths.
pub fn letter_chem_vi(c: char) -> Option<&'static str> {
    if c == 'p' { Some("phê") } else { letter_vi(c) }
}

/// The fixed phrases above, for sentences read in English.
pub const ENGLISH: &[(&str, &str)] = &[
    ("bằng", "equals"),
    ("nhỏ hơn", "less than"),
    ("lớn hơn", "greater than"),
    ("nhỏ hơn hoặc bằng", "less than or equal to"),
    ("lớn hơn hoặc bằng", "greater than or equal to"),
    ("khác", "not equal to"),
    ("xấp xỉ", "approximately"),
    ("thuộc", "in"),
    ("không thuộc", "not in"),
    ("là tập con của", "subset of"),
    ("đến", "to"),
    ("suy ra", "implies"),
    ("tương đương", "if and only if"),
    ("cộng", "plus"),
    ("trừ", "minus"),
    ("âm", "negative"),
    ("nhân", "times"),
    ("chia", "divided by"),
    ("phần", "over"),
    ("trên", "over"),
    ("cộng trừ", "plus or minus"),
    ("trừ cộng", "minus or plus"),
    ("mũ", "to the power"),
    ("mũ trừ", "to the power minus"),
    ("bình phương", "squared"),
    ("lập phương", "cubed"),
    ("căn bậc hai", "square root of"),
    ("căn bậc ba", "cube root of"),
    ("xích ma", "sigma"),
    ("tích", "product"),
    ("tích phân", "integral"),
    ("đạo hàm riêng", "partial"),
    ("với mọi", "for all"),
    ("tồn tại", "there exists"),
    ("góc", "angle"),
    ("phủ định", "not"),
    ("hợp", "union"),
    ("giao", "intersect"),
    ("tỷ lệ với", "proportional to"),
    ("vuông góc với", "perpendicular to"),
    ("song song với", "parallel to"),
    ("giai thừa", "factorial"),
    ("phẩy", "prime"),
    ("phần trăm", "percent"),
    ("độ", "degrees"),
    ("giá trị tuyệt đối của", "the absolute value of"),
    ("của", "of"),
    ("cơ số", "base"),
    ("vô cùng", "infinity"),
    ("nhân mười", "times ten"),
    ("cốt", "cos"),
    ("tang", "tan"),
    ("cô tang", "cotangent"),
    ("lờ nờ", "natural log"),
    ("an pha", "alpha"),
    ("bê ta", "beta"),
    ("gam ma", "gamma"),
    ("đen ta", "delta"),
    ("ép xi lon", "epsilon"),
    ("thê ta", "theta"),
    ("lam đa", "lambda"),
    ("muy", "mu"),
    ("pi", "pi"),
    ("rô", "rho"),
    ("tô", "tau"),
    ("phi", "phi"),
    ("ô mê ga", "omega"),
    ("mét trên giây", "meters per second"),
    ("mét trên giây bình phương", "meters per second squared"),
];
