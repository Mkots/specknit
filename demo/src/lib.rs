//! The demo of specknit: a requirement changes, the tests stay green, and `specknit trace` names
//! the code and the test that were made for the old requirement.
//!
//! All output in the terminal is read from `captures/`, which holds what the commands printed.
use fframes::{
    AnimateRuntimeInput, AudioMap, Color, Duration, FFramesContext, FontQuery, Frame, Svgr, Video,
    animation::{AnimationRuntime, Easing},
    include_media_dir,
};
use std::sync::LazyLock;

include_media_dir!(pub struct DemoMedia, "media");

pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;
const SECONDS: f32 = 35.5;

// The colors and fonts of the website.
const GROUND: &str = "#17141a";
const RAISED: &str = "#1d1921";
const SUNKEN: &str = "#100e13";
const LINE: &str = "#3a3342";
const TEXT: &str = "#f4eff5";
const QUIET: &str = "#b9afbf";
const YARN: &str = "#fa2f31";
const TWIST: &str = "#7d0c10";
const FINE: &str = "#83d8a8";
const STALE: &str = "#f6bd66";
const DISPLAY: &str = "Bricolage Grotesque 96pt ExtraBold";
const BODY: &str = "Onest";
const CODE: &str = "JetBrains Mono";

const TEST_OUTPUT: &str = include_str!("../captures/test-stale.txt");
const TRACE_STALE: &str = include_str!("../captures/trace-stale.txt");
const TRACE_FIXED: &str = include_str!("../captures/trace-fixed.txt");

// When things happen, in seconds.
const ZOOM_IN: f32 = 3.5;
const NEW_NUMBER: f32 = 4.9;
const NEW_REVISION: f32 = 5.9;
const TERMINAL_UP: f32 = 7.7;
const TEST_TYPED: f32 = 8.3;
const TRACE_SCREEN: f32 = 12.4;
const TRACE_TYPED: f32 = 12.8;
const TERMINAL_DOWN: f32 = 19.4;
const SNAP: f32 = 20.1;
const FIX_CODE: f32 = 25.0;
const FIX_TEST: f32 = 25.7;
const MEND: f32 = 26.5;
const CHECK_AGAIN: f32 = 27.3;
const OUTRO: f32 = 30.2;

static OUT: LazyLock<AnimationRuntime> =
    LazyLock::new(|| AnimationRuntime::new(0.45, &Easing::EaseOut));
static IN_OUT: LazyLock<AnimationRuntime> =
    LazyLock::new(|| AnimationRuntime::new(0.9, &Easing::EaseInOut));
static SPRING: LazyLock<AnimationRuntime> = LazyLock::new(|| {
    AnimationRuntime::new(
        3.0,
        &Easing::Spring {
            mass: 1.0,
            stiffness: 170.0,
            damping: 20.0,
        },
    )
});
static RECOIL: LazyLock<AnimationRuntime> = LazyLock::new(|| {
    AnimationRuntime::new(
        3.0,
        &Easing::Spring {
            mass: 1.0,
            stiffness: 220.0,
            damping: 11.0,
        },
    )
});

/// 0 to 1 from `start` on.
fn go(frame: &Frame, start: f32, runtime: &'static LazyLock<AnimationRuntime>) -> f32 {
    frame.animate_runtime(AnimateRuntimeInput {
        on_second: start,
        from: 0.0,
        to: 1.0,
        animation_runtime: runtime,
    })
}

fn mix(from: f32, to: f32, part: f32) -> f32 {
    from + (to - from) * part
}

/// 1 between two times, with soft ends.
fn during(frame: &Frame, start: f32, end: f32) -> f32 {
    go(frame, start, &OUT) - go(frame, end, &OUT)
}

fn width<'a>(
    frame: &mut Frame,
    ctx: &FFramesContext<'a, '_>,
    family: &'a str,
    size: usize,
    weight: u16,
    text: &'a str,
) -> f32 {
    let font = FontQuery {
        family,
        size,
        weight,
        ..Default::default()
    };
    frame.text_width(ctx, font, text).unwrap_or(0) as f32
}

/// Spaces that SVG does not collapse.
fn keep(text: &str) -> String {
    text.replace(' ', "\u{a0}")
}

pub struct DemoVideo {
    /// One path for each row of the knitted ground.
    rows: Vec<String>,
    trace: Vec<Row>,
}

/// A line of the terminal.
struct Row {
    text: String,
    indent: usize,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Item,
    Detail,
    Plain,
    Verdict,
}

/// The output of `specknit trace`, wrapped at words like in a window of 88 columns.
fn trace_rows(output: &str) -> Vec<Row> {
    const COLUMNS: usize = 88;
    let mut rows = Vec::new();
    for line in output.trim_end().lines() {
        let kind = match line {
            _ if line.starts_with('✘') => Kind::Item,
            _ if line.trim_start().starts_with('•') => Kind::Detail,
            "ok" | "not ok" => Kind::Verdict,
            _ => Kind::Plain,
        };
        let body = line.trim_start_matches("✘ ");
        let text = body.trim_start();
        let mut indent = body.len() - text.len();
        if kind != Kind::Detail {
            rows.push(Row {
                text: text.into(),
                indent,
                kind,
            });
            continue;
        }
        let mut current = String::new();
        for word in text.split(' ') {
            if indent + current.chars().count() + word.chars().count() + 1 > COLUMNS {
                rows.push(Row {
                    text: std::mem::take(&mut current),
                    indent,
                    kind,
                });
                indent = 6;
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        rows.push(Row {
            text: current,
            indent,
            kind,
        });
    }
    rows
}

impl DemoVideo {
    pub fn new() -> Self {
        let rows = (0..26)
            .map(|row| {
                (0..36)
                    .map(|column| {
                        let (x, y) = (column * 56 - 20, row * 44 - 20);
                        format!("M{} {}c0 16 8 26 20 36c12 -10 20 -20 20 -36", x + 8, y + 2)
                    })
                    .collect()
            })
            .collect();
        Self {
            rows,
            trace: trace_rows(TRACE_STALE),
        }
    }
}

impl std::fmt::Debug for DemoVideo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DemoVideo").finish()
    }
}

impl Video for DemoVideo {
    const FPS: usize = 30;
    const WIDTH: usize = WIDTH;
    const HEIGHT: usize = HEIGHT;
    const BACKGROUND_COLOR: Color = Color::BLACK;

    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(SECONDS)
    }

    fn audio(&self) -> AudioMap<'_> {
        AudioMap::none()
    }

    fn render_frame<'b>(&'b self, mut frame: Frame, ctx: &FFramesContext<'b, '_>) -> Svgr<'b> {
        let story = 1.0 - go(&frame, OUTRO, &OUT);
        let content = if story > 0.0 {
            let world = self.world(&mut frame, ctx);
            let terminal = self.terminal(&frame);
            let captions = captions(&mut frame, ctx);
            fframes::svgr!(<g opacity={story}>{world}{terminal}{captions}</g>)
        } else {
            Svgr::empty()
        };
        let outro = self.outro(&mut frame, ctx);
        fframes::svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" width={WIDTH} height={HEIGHT} viewBox="0 0 1920 1080">
                <rect width="1920" height="1080" fill={GROUND} />
                {content}
                {outro}
            </svg>
        )
    }
}

/// The sentences above the picture: text, start, end.
const CAPTIONS: [(&str, f32, f32); 6] = [
    ("One requirement. Its code. Its test.", -1.0, ZOOM_IN - 0.2),
    (
        "Then the requirement changes.",
        ZOOM_IN + 0.1,
        TERMINAL_UP - 0.1,
    ),
    (
        "The agent says “done”. The tests pass.",
        TERMINAL_UP + 0.2,
        TRACE_SCREEN - 0.1,
    ),
    ("specknit disagrees.", 13.9, TERMINAL_DOWN),
    (
        "The code still locks after 5.",
        TERMINAL_DOWN + 0.5,
        FIX_CODE - 0.6,
    ),
    ("Fix it, and the thread holds again.", FIX_CODE - 0.3, OUTRO),
];

fn captions<'a>(frame: &mut Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
    let t = frame.seconds();
    let Some(&(text, start, end)) = CAPTIONS
        .iter()
        .find(|(_, start, end)| t >= *start && t < end + 0.25)
    else {
        return Svgr::empty();
    };
    let space = 22.0;
    let mut x = 120.0;
    let mut words: Vec<Svgr> = Vec::new();
    for (index, word) in text.split(' ').enumerate() {
        let at = start + index as f32 * 0.07;
        let y = 176.0 + 46.0 * (1.0 - go(frame, at, &SPRING));
        words.push(fframes::svgr!(<text x={x} y={y} opacity={go(frame, at, &OUT)}>{word}</text>));
        x += width(frame, ctx, DISPLAY, 80, 800, word) + space;
    }
    let leave = ((t - end) / 0.25).clamp(0.0, 1.0);
    fframes::svgr!(<g font-family={DISPLAY} font-size="80" font-weight="800" fill={TEXT} opacity={1.0 - leave}>{words}</g>)
}

/// A character that rolls from `old` to `new`, on a baseline.
fn roll<'a>(
    x: f32,
    y: f32,
    size: f32,
    old: &'a str,
    new: &'a str,
    part: f32,
    color: &'a str,
) -> Svgr<'a> {
    let shift = size * 0.7;
    let flat = part.clamp(0.0, 1.0);
    fframes::svgr!(<g>
        <text x={x} y={y - shift * part} opacity={(1.0 - flat * 2.0).max(0.0)}>{old}</text>
        <text x={x} y={y + shift * (1.0 - part)} opacity={(flat * 2.0 - 1.0).max(0.0)} fill={color}>{new}</text>
    </g>)
}

/// The size of code on the cards, and the width of a character in it.
const CODE_SIZE: f32 = 36.0;
const COLUMN: f32 = CODE_SIZE * 0.6;

/// Code with one character that rolls: the text before it, both values, the text after it.
struct Rolling<'a> {
    before: &'a str,
    old: &'a str,
    new: &'a str,
    after: &'a str,
}

/// The font joins `//` and `>=` into one sign, so their characters are drawn apart.
fn unjoined<'a>(x: f32, y: f32, text: &str) -> Vec<Svgr<'a>> {
    let cut = text.find("//").or(text.find(">=")).map_or(0, |at| at + 1);
    let (left, right) = text.split_at(cut);
    vec![
        fframes::svgr!(<text x={x} y={y}>{keep(left)}</text>),
        fframes::svgr!(<text x={x + cut as f32 * COLUMN} y={y}>{keep(right)}</text>),
    ]
}

fn code_line<'a>(x: f32, y: f32, line: &Rolling<'a>, part: f32, changed: &'a str) -> Svgr<'a> {
    let at = x + line.before.chars().count() as f32 * COLUMN;
    fframes::svgr!(<g>
        {unjoined(x, y, line.before)}
        {roll(at, y, CODE_SIZE, line.old, line.new, part, changed)}
        <text x={at + COLUMN} y={y}>{keep(line.after)}</text>
    </g>)
}

/// ✔ and ✘, which the fonts do not have.
fn mark<'a>(x: f32, y: f32, good: bool, scale: f32) -> Svgr<'a> {
    let (d, color) = if good {
        ("M2 13 L10 21 L25 3", FINE)
    } else {
        ("M3 3 L22 22 M22 3 L3 22", STALE)
    };
    fframes::svgr!(<path d={d} transform={format!("translate({x} {y}) scale({scale})")} fill="none" stroke={color}
        stroke-width="5" stroke-linecap="round" stroke-linejoin="round" />)
}

/// A thread from the requirement to a card. `gap` is 0 when it holds and 1 when it is torn.
fn cord<'a>(end_y: f32, drawn: f32, gap: f32) -> Svgr<'a> {
    let (x0, x1, y0) = (824.0, 1036.0, 620.0);
    let point = |u: f32| {
        let v = 1.0 - u;
        let (a, b, c, d) = (v * v * v, 3.0 * v * v * u, 3.0 * v * u * u, u * u * u);
        let x = a * x0 + b * mix(x0, x1, 0.58) + c * mix(x0, x1, 0.42) + d * x1;
        let y = a * y0 + b * y0 + c * end_y + d * end_y;
        // Torn ends hang down and pull back to their cards.
        let loose = if u < 0.5 { u / 0.5 } else { (1.0 - u) / 0.5 };
        let pull = if u < 0.5 { -30.0 } else { 30.0 };
        (
            x + pull * gap * loose * loose,
            y + 44.0 * gap * loose * loose,
        )
    };
    let path = |from: f32, to: f32| {
        let mut d = String::new();
        for step in 0..=24 {
            let (x, y) = point(mix(from, to, step as f32 / 24.0));
            d.push_str(&format!(
                "{}{x:.2} {y:.2}",
                if step == 0 { "M" } else { "L" }
            ));
        }
        d
    };
    if drawn < 0.01 {
        return Svgr::empty();
    }
    let open = gap.abs();
    let d = if open > 0.02 {
        format!(
            "{}{}",
            path(0.0, 0.5 - 0.06 * open.min(1.2)),
            path(0.5 + 0.06 * open.min(1.2), 1.0)
        )
    } else {
        path(0.0, drawn)
    };
    fframes::svgr!(<g fill="none" stroke-linejoin="round">
        <path d={d.clone()} stroke={YARN} stroke-width="15" stroke-linecap="round" />
        <path d={d} stroke={TWIST} stroke-width="11" stroke-dasharray="4 10" />
    </g>)
}

/// Whether a card belongs to the current requirement.
struct State {
    /// The last change, from 0 to 1.
    fresh: f32,
    stale: f32,
}

fn made_card<'a>(
    y: f32,
    title: &'a str,
    tag: &Rolling<'a>,
    code: &Rolling<'a>,
    fixed: f32,
    alarm: f32,
    state: &State,
) -> Svgr<'a> {
    let border = if state.stale > 0.5 {
        STALE
    } else if state.fresh > 0.5 {
        FINE
    } else {
        LINE
    };
    let number = if alarm > 0.5 { STALE } else { TEXT };
    let alarm_x = 1084.0 + code.before.chars().count() as f32 * COLUMN;
    fframes::svgr!(<g transform={format!("translate(0 {y})")}>
        <rect x="1040" y="0" width="760" height="260" rx="24" fill={RAISED} stroke={border} stroke-width="3" />
        <text x="1084" y="62" font-family={BODY} font-size="34" font-weight="600" fill={TEXT}>{title}</text>
        <g opacity={state.fresh}>
            {mark(1600.0, 38.0, true, 1.0)}
            <text x="1756" y="60" text-anchor="end" font-family={BODY} font-size="30" font-weight="600" fill={FINE}>"Current"</text>
        </g>
        <g opacity={state.stale}>
            {mark(1548.0, 38.0, false, 0.95)}
            <text x="1756" y="60" text-anchor="end" font-family={BODY} font-size="30" font-weight="600" fill={STALE}>"Made for #1"</text>
        </g>
        <g font-family={CODE} font-size={CODE_SIZE} letter-spacing="0.01" font-weight="700" fill={YARN}>{code_line(1084.0, 142.0, tag, fixed, FINE)}</g>
        <rect x={alarm_x - 1.0} y="213" width="24" height="6" rx="3" fill={STALE} opacity={alarm} />
        <g font-family={CODE} font-size={CODE_SIZE} letter-spacing="0.01" font-weight="400" fill={TEXT}>
            {code_line(1084.0, 202.0, code, fixed, FINE)}
        </g>
        <text x={alarm_x} y="202" font-family={CODE} font-size={CODE_SIZE} letter-spacing="0.01" font-weight="700" fill={number} opacity={alarm}>{code.old}</text>
    </g>)
}

impl DemoVideo {
    /// The requirement, its code and its test, with the threads between them.
    fn world<'a>(&'a self, frame: &mut Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        let near = go(frame, ZOOM_IN, &IN_OUT) - go(frame, TERMINAL_DOWN - 0.7, &IN_OUT);
        // A slow drift, so that no shot stands completely still.
        let scale = mix(1.0, 1.6, near) + 0.006 * (t * 0.5).sin();
        let (x, y) = (
            960.0 - mix(960.0, 470.0, near) * scale,
            620.0 - 620.0 * scale,
        );
        let seen = 1.0 - during(frame, TERMINAL_UP, TERMINAL_DOWN);

        let raised = go(frame, NEW_NUMBER, &SPRING);
        let revision = go(frame, NEW_REVISION, &SPRING);
        let torn = go(frame, SNAP, &RECOIL);
        let mended = go(frame, MEND, &IN_OUT);
        let gap = torn * (1.0 - mended);
        let stale = go(frame, SNAP + 0.1, &OUT);
        let alarm = during(frame, SNAP + 0.9, FIX_CODE - 0.1);
        let code_fixed = go(frame, FIX_CODE, &SPRING);
        let test_fixed = go(frame, FIX_TEST, &SPRING);
        // Before the change both are current, and nothing is said while it is looked at.
        let first = go(frame, 1.2, &OUT) * (1.0 - go(frame, NEW_REVISION, &OUT));
        let again = go(frame, MEND + 0.5, &OUT);
        let state = |fixed_at: f32| State {
            fresh: first + again,
            stale: stale * (1.0 - go(frame, fixed_at, &OUT)),
        };
        let (code_state, test_state) = (state(FIX_CODE), state(FIX_TEST));

        let code = made_card(
            320.0,
            "Code",
            &Rolling {
                before: concat!("// [im", "pl:login/fr-001#"),
                old: "1",
                new: "2",
                after: "]",
            },
            &Rolling {
                before: "return failedLogins >= ",
                old: "5",
                new: "3",
                after: ";",
            },
            code_fixed,
            alarm,
            &code_state,
        );
        let test = made_card(
            660.0,
            "Test",
            &Rolling {
                before: concat!("// [te", "st:login/fr-001#"),
                old: "1",
                new: "2",
                after: "]",
            },
            &Rolling {
                before: "expect(isLocked(",
                old: "5",
                new: "3",
                after: ")).toBe(true);",
            },
            test_fixed,
            0.0,
            &test_state,
        );

        let before = width(frame, ctx, BODY, 48, 500, "after") + 15.0;
        let digit = width(frame, ctx, BODY, 48, 500, "5") + 13.0;
        let glow = during(frame, NEW_NUMBER, NEW_REVISION - 0.1);
        let ring = during(frame, NEW_REVISION, TERMINAL_UP);
        fframes::svgr!(<g transform={format!("translate({x} {y}) scale({scale})")} opacity={seen}>
            {cord(450.0, go(frame, 0.15, &IN_OUT), gap)}
            {cord(790.0, go(frame, 0.35, &IN_OUT), gap)}
            {code}
            {test}
            <rect x="120" y="460" width="700" height="320" rx="24" fill={RAISED} stroke={LINE} stroke-width="3" />
            <text x="168" y="526" font-family={BODY} font-size="34" font-weight="600" fill={TEXT}>"Requirement"</text>
            <g font-family={CODE} font-size={CODE_SIZE} letter-spacing="0.01" font-weight="700" fill={YARN}>
                {code_line(168.0, 594.0, &Rolling { before: "req:login/fr-001#", old: "1", new: "2", after: "" }, revision, FINE)}
            </g>
            <rect x="535" y="605" width="22" height="5" rx="2.5" fill={FINE} opacity={ring} />
            <g font-family={BODY} font-size="48" font-weight="500" fill={TEXT}>
                <text x="168" y="672">"The account MUST lock"</text>
                <text x="168" y="734">"after"</text>
                {roll(168.0 + before, 734.0, 48.0, "5", "3", raised, FINE)}
                <text x={168.0 + before + digit} y="734">"failed logins."</text>
            </g>
            <rect x={168.0 + before - 8.0} y="746" width={digit + 3.0} height="5" rx="2.5" fill={FINE} opacity={glow} />
            {self.checked_again(frame)}
        </g>)
    }

    /// The second run of `specknit trace`, under the cards.
    fn checked_again<'a>(&'a self, frame: &Frame) -> Svgr<'a> {
        let shown = go(frame, CHECK_AGAIN, &OUT);
        if shown < 0.01 {
            return Svgr::empty();
        }
        let verdict = TRACE_FIXED.trim_end().lines().last().unwrap_or_default();
        let y = 846.0 + 40.0 * (1.0 - go(frame, CHECK_AGAIN, &SPRING));
        fframes::svgr!(<g opacity={shown} transform={format!("translate(120 {y})")} font-family={CODE}>
            <rect width="700" height="74" rx="16" fill={SUNKEN} stroke={LINE} stroke-width="3" />
            <text x="30" y="48" font-size="32" fill={YARN}>"$"</text>
            <text x="68" y="48" font-size="32" fill={TEXT}>{keep(&typed("specknit trace", frame, CHECK_AGAIN + 0.3))}</text>
            <text x="630" y="48" font-size="36" font-weight="700" fill={FINE} opacity={go(frame, CHECK_AGAIN + 1.2, &OUT)}>{verdict}</text>
        </g>)
    }

    /// The window with the runs of the tests and of `specknit trace`.
    fn terminal<'a>(&'a self, frame: &Frame) -> Svgr<'a> {
        let up = go(frame, TERMINAL_UP, &SPRING);
        let down = go(frame, TERMINAL_DOWN, &IN_OUT);
        if up <= 0.0 || down >= 1.0 {
            return Svgr::empty();
        }
        // The window grows for the longer output.
        let tall = go(frame, TRACE_SCREEN, &IN_OUT);
        let y = mix(330.0, 246.0, tall) + 860.0 * (1.0 - up) + 860.0 * down;
        let screen = if frame.seconds() < TRACE_SCREEN {
            self.tests(frame)
        } else {
            self.traced(frame)
        };
        fframes::svgr!(<g transform={format!("translate(120 {y})")} font-family={CODE} letter-spacing="0.01">
            <rect width="1680" height={mix(500.0, 780.0, tall)} rx="24" fill={SUNKEN} stroke={LINE} stroke-width="3" />
            {screen}
        </g>)
    }

    fn tests<'a>(&'a self, frame: &Frame) -> Svgr<'a> {
        let lines: Vec<Svgr> = TEST_OUTPUT
            .lines()
            .filter(|line| line.contains("passed"))
            .enumerate()
            .map(|(index, line)| {
                let (name, count) = line.split_once(" 1 ").unwrap_or((line, ""));
                let y = 290 + index * 88;
                fframes::svgr!(<g opacity={go(frame, TEST_TYPED + 1.1 + index as f32 * 0.12, &OUT)} font-size="52">
                    <text x="380" y={y} text-anchor="end" fill={QUIET}>{keep(name.trim())}</text>
                    <text x="420" y={y} fill={FINE} font-weight="700">{keep(&format!("1 {count}"))}</text>
                </g>)
            })
            .collect();
        fframes::svgr!(<g>
            <text x="60" y="140" font-size="52" fill={YARN}>"$"</text>
            <text x="122" y="140" font-size="52" fill={TEXT}>{keep(&typed("npm test", frame, TEST_TYPED))}</text>
            {lines}
        </g>)
    }

    fn traced<'a>(&'a self, frame: &Frame) -> Svgr<'a> {
        let printed = TRACE_TYPED + 0.95;
        // Then only the places and the verdict stay bright.
        let focus = go(frame, printed + 2.4, &OUT);
        let mut y = 112.0;
        let lines: Vec<Svgr> = self
            .trace
            .iter()
            .enumerate()
            .map(|(index, row)| {
                y += if row.text.is_empty() { 18.0 } else { 39.0 };
                let x = 48.0 + (row.indent + if row.kind == Kind::Item { 2 } else { 0 }) as f32 * 16.8;
                let (color, weight, rest) = match row.kind {
                    Kind::Item => (STALE, 700, 1.0),
                    Kind::Verdict => (STALE, 700, 1.0),
                    _ => (QUIET, 400, 0.45),
                };
                let sign = if row.kind == Kind::Item { mark(49.0, y - 19.0, false, 0.75) } else { Svgr::empty() };
                let shown = if frame.seconds() >= printed + index as f32 * 0.035 { mix(1.0, rest, focus) } else { 0.0 };
                let size = if row.kind == Kind::Verdict { mix(28.0, 44.0, focus) } else { 28.0 };
                fframes::svgr!(<g opacity={shown}>
                    {sign}
                    <text x={x} y={y + size - 28.0} font-size={size} font-weight={weight} fill={color}>{keep(&row.text)}</text>
                </g>)
            })
            .collect();
        fframes::svgr!(<g>
            <text x="48" y="74" font-size="36" fill={YARN}>"$"</text>
            <text x="91" y="74" font-size="36" fill={TEXT}>{keep(&typed("specknit trace", frame, TRACE_TYPED))}</text>
            {lines}
        </g>)
    }

    fn outro<'a>(&'a self, frame: &mut Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        if frame.seconds() < OUTRO {
            return Svgr::empty();
        }
        let start = OUTRO + 0.15;
        // The ground is knitted row by row, from the bottom.
        let rows: Vec<Svgr> = self
            .rows
            .iter()
            .rev()
            .enumerate()
            .map(|(index, d)| {
                fframes::svgr!(<path d={d.as_str()} opacity={go(frame, start + index as f32 * 0.045, &OUT)} />)
            })
            .collect();
        let Some(logo) = ctx.get_image("logo.png") else {
            return Svgr::empty();
        };
        let rise = |at: f32| format!("translate(0 {})", 50.0 * (1.0 - go(frame, at, &SPRING)));
        fframes::svgr!(<g>
            <defs>
                <linearGradient id="fade" x1="0" y1="0" x2="1" y2="0">
                    <stop offset="0.35" stop-color="#17141a" stop-opacity="1" />
                    <stop offset="1" stop-color="#17141a" stop-opacity="0.1" />
                </linearGradient>
            </defs>
            <g fill="none" stroke={YARN} stroke-width="14" stroke-linecap="round" stroke-linejoin="round" opacity="0.26">{rows}</g>
            <rect width="1920" height="1080" fill="url(#fade)" opacity={go(frame, OUTRO, &OUT)} />
            <g opacity={go(frame, start + 0.2, &OUT)} transform={rise(start + 0.2)}>
                <image href={logo.href()} x="124" y="150" width="112" height="112" />
                <text x="262" y="228" font-family={DISPLAY} font-size="66" font-weight="800" fill={TEXT}>"specknit"</text>
            </g>
            <g opacity={go(frame, start + 0.4, &OUT)} transform={rise(start + 0.4)}>
                <text x="124" y="470" font-family={DISPLAY} font-size="136" font-weight="800" letter-spacing="-4" fill={TEXT}>"Verify what your AI agents"</text>
            </g>
            <g opacity={go(frame, start + 0.7, &OUT)} transform={rise(start + 0.7)}>
                <text x="124" y="612" font-family={DISPLAY} font-size="136" font-weight="800" letter-spacing="-4" fill={YARN}>"actually built."</text>
            </g>
            <g opacity={go(frame, start + 1.2, &OUT)} transform={rise(start + 1.2)} font-family={CODE} font-size="48">
                <text x="128" y="806" fill={YARN}>"$"</text>
                <text x="186" y="806" fill={TEXT}>{keep("npm install -g specknit")}</text>
            </g>
            <g opacity={go(frame, start + 1.45, &OUT)} transform={rise(start + 1.45)}>
                <text x="128" y="896" font-family={BODY} font-size="40" font-weight="500" fill={QUIET}>"mkots.github.io/specknit"</text>
            </g>
        </g>)
    }
}

/// The part of a command that is typed so far.
fn typed(command: &str, frame: &Frame, start: f32) -> String {
    let count = ((frame.seconds() - start) / 0.05).max(0.0) as usize;
    let mut text: String = command.chars().take(count).collect();
    if count < command.len() + 8 {
        text.push('_');
    }
    text
}
