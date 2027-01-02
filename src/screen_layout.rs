use serde::{Deserialize, Serialize};

pub(crate) const LAYOUT_SCRIPT: &str = include_str!("screen_layout.js");
/// More measures of the same page, named inside the layout script.
pub(crate) const BOXES_SCRIPT: &str = include_str!("screen_boxes.js");

/// A measure of the standing page. The amount of each is larger when the fault is worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub enum Rule {
    ShortScroll,
    Flush,
    BarOffset,
    BoxedIcon,
    CrampedBar,
    Gutter,
    Stretched,
    Narrow,
    DeadScroll,
    NoWayBack,
    HiddenSize,
    SmallField,
    Unload,
    ScriptWeight,
    /// Too wide or cut off, seen after a resize. At the width of the screen this is `Fault::Overflow`.
    Cut,
    /// More loading views follow each other than are judged.
    ChainLeft,
    DataInLine,
    /// A data request failed, so the view after it is not the view with the data.
    AfterFailure,
    BlankBusy,
    BlankLoading,
    LateControl,
    ChangedHeading,
    FailureHidden,
    ShownAgain,
    Remount,
    BlankFrame,
    PressedShift,
    SlowTap,
    LongFrame,
    NoMotion,
    LayoutMotion,
    ReducedMotion,
    HeadingAdrift,
    Covered,
    StuckHidden,
    MenuCut,
    BarCut,
    EdgeText,
    NoImage,
    ControlCut,
    FoldHeader,
    TwoWindows,
    LowAction,
    NestedScroll,
    LostEnd,
    LostText,
    NoCue,
    Touching,
    SmallText,
    WrappedLabel,
    LateMedia,
    OpenJump,
    FlushBlock,
    FarEnds,
    DragJump,
    FixedLost,
    SameButton,
    BentStripe,
    CutName,
    /// Neither the audit nor the page script can tell the contrast of the text.
    ContrastUnchecked,
    BarMoved,
    WidthJump,
    BarResized,
    OldGround,
    NotAtTop,
    TapLost,
    ListBlanked,
    EntranceAgain,
    RebuiltAtStart,
    SentEmpty,
    StepBack,
    TabsNoRole,
    SentUnread,
    SignInPage,
}

impl Rule {
    pub(crate) fn is_told(self) -> bool {
        matches!(
            self,
            Rule::ChainLeft
                | Rule::AfterFailure
                | Rule::ContrastUnchecked
                | Rule::TabsNoRole
                | Rule::SentUnread
                | Rule::SignInPage
        )
    }
}

/// The widths of a plan that names none.
pub(crate) const WIDTHS: [u32; 3] = [390, 768, 1280];

/// The ends of the width range that the open page is resized to, after its capture at `width`.
pub(crate) fn ends(width: u32) -> &'static [u32] {
    match width {
        390 => &[320],
        1280 => &[1920, 2560],
        _ => &[],
    }
}

pub(crate) fn text(rule: Rule, element: &str, amount: u32) -> String {
    match rule {
        Rule::ShortScroll => {
            format!("{element} is a scroll box that shows less than its first row by {amount} px")
        }
        Rule::Flush => format!("{element} stands within 4 px of a drawn border or divider"),
        Rule::BarOffset => {
            format!("{element} does not start on the edge of the box below it, {amount} px off")
        }
        Rule::BoxedIcon => format!("{element} is an icon button that draws a box in a bar"),
        Rule::CrampedBar => format!("{element} takes {amount} % of the height of its bar"),
        Rule::Gutter => format!("{element} has side gaps that differ by {amount} px"),
        Rule::Stretched => {
            format!("the column of {amount} px has a line of text that is too long")
        }
        Rule::Narrow => {
            format!("the page leaves {amount} px of a wide screen beside one narrow column")
        }
        Rule::DeadScroll => format!("the page scrolls {amount} px with nothing there"),
        Rule::NoWayBack => "the page of one item has no link back to its list".to_owned(),
        Rule::HiddenSize => format!(
            "{element} skips its drawing (content-visibility) and has no size, so the scroll bar jumps"
        ),
        Rule::SmallField => format!("{element} has text under 16 px, so a phone zooms on focus"),
        Rule::Unload => {
            "the page listens for unload, so it loses the back and forward cache".to_owned()
        }
        // The amount is in bytes, so that only the words are rounded.
        Rule::ScriptWeight => format!(
            "the page loads {} kB of its own scripts; load the new part only when it is used",
            amount.saturating_add(500) / 1000
        ),
        Rule::Cut => format!("{element} is {amount} px too wide"),
        Rule::AfterFailure => {
            "a data request failed, so what the page shows after it is not judged".to_owned()
        }
        Rule::ChainLeft => format!(
            "more than {amount} loading views follow each other; the later ones are not judged"
        ),
        Rule::DataInLine => format!(
            "the page asks for its data more than {amount} times in a line, each time only after the answer before, so a person waits for the sum; ask together for what needs no earlier answer"
        ),
        Rule::BlankBusy => format!("{element} is busy and shows nothing while its data loads"),
        Rule::BlankLoading => "the page shows nothing while its data loads".to_owned(),
        Rule::LateControl if amount > 1 => {
            format!("{element} moves by {amount} px when a control comes while the data loads")
        }
        Rule::LateControl => {
            format!("{element} is covered by a control that comes while the data loads")
        }
        Rule::ChangedHeading => format!("{element} changes its words when the data arrives"),
        Rule::FailureHidden => {
            "the page keeps its loading view when the data does not come".to_owned()
        }
        Rule::ShownAgain => format!("{element} shows less than before while it loads again"),
        Rule::Remount => format!("{element} is built again by the step"),
        Rule::BlankFrame => "the page is blank for a moment after the step".to_owned(),
        Rule::PressedShift => {
            format!("{element} moves away under the finger when it is pressed, by {amount} px")
        }
        Rule::SlowTap => "a tap takes more than 200 ms until the page answers".to_owned(),
        Rule::LongFrame => "one task holds a frame for more than 200 ms after a step".to_owned(),
        Rule::NoMotion => format!("{element} appears with no motion"),
        Rule::LayoutMotion => format!(
            "{element} is animated by its size or place, which lays the page out in every frame"
        ),
        Rule::ReducedMotion => {
            format!("{element} moves although the person asked for less motion")
        }
        Rule::HeadingAdrift => format!(
            "{element} stands nearer to the text above it than to its own text, by {amount} px"
        ),
        Rule::Covered => format!("{element} has text that another thing is drawn over"),
        Rule::StuckHidden => {
            format!("{element} is still see-through when the page stands, and nothing opens it")
        }
        Rule::MenuCut => format!("{element} is an open menu that is cut off by {amount} px"),
        Rule::BarCut => format!(
            "{element} is a bar at the edge of the screen, and {amount} px of it stand past the screen"
        ),
        Rule::EdgeText => {
            format!("{element} has a block of text that touches the edge of the page")
        }
        Rule::NoImage => format!("{element} is an image with no source"),
        Rule::ControlCut => {
            format!("{element} is cut off by a box that does not scroll, by {amount} px")
        }
        Rule::NestedScroll => format!(
            "{element} scrolls inside a box that scrolls the same way, and is {amount} px long there"
        ),
        Rule::LostEnd => {
            format!("the last {amount} px of {element} can never be scrolled into view")
        }
        Rule::LostText if element == "screen" => {
            format!("the page does not scroll, and {amount} px of its text are below the window")
        }
        Rule::LostText => format!("{element} cuts off {amount} px of its text and does not scroll"),
        Rule::NoCue => format!(
            "{element} opens something and looks like plain text, as do {amount} rows of its list"
        ),
        Rule::Touching => format!("{element} touches the drawn block above it"),
        Rule::SmallText => format!("{element} has text of {} px, less than the least size, 11 px", 11_u32.saturating_sub(amount)),
        Rule::WrappedLabel => format!("{element} is a button whose words break into {amount} lines"),
        Rule::LateMedia => format!(
            "{element} has no size of its own, so what stands around it moves by up to {amount} px when it comes"
        ),
        Rule::OpenJump => format!("{element} jumps by {amount} px while the page opens"),
        Rule::DragJump => format!(
            "a drag makes the page or its list jump by {amount} px while the pointer is far from an edge"
        ),
        Rule::FarEnds => format!(
            "the rows of {element} have {amount} px of empty space between their first and last content; give the list a width limit, or put the cells next to each other"
        ),
        Rule::FlushBlock => format!(
            "{element} is a coloured block on the line of its card, and what stands beside it is not"
        ),
        Rule::FixedLost => format!(
            "{element} is fixed to a parent that is transformed or filtered, so it moves with the page"
        ),
        Rule::SameButton => format!(
            "{element} says the same as another button beside it, {amount} in all; name what each one does"
        ),
        Rule::BentStripe => format!(
            "{element} has one side of {amount} px that bends around its round corners; take the stripe or the corners away"
        ),
        Rule::CutName => format!(
            "{element} is a name in the navigation that is cut by {amount} px; give it room, or its whole words as its title"
        ),
        Rule::ContrastUnchecked => format!("contrast not checked for {element}"),
        Rule::BarMoved => format!("{element} moves by {amount} px when the view changes"),
        Rule::WidthJump => "the page changes its width with the step, because it has a scroll bar only before or only after it; set scrollbar-gutter: stable on the root element".to_owned(),
        Rule::BarResized => format!(
            "{element} changes its height by {amount} px when its switch is pressed"
        ),
        Rule::OldGround => format!(
            "the page keeps its old colour below its content, for {amount} px, after a step changes the colour of the body; set the colour on the root element"
        ),
        Rule::NotAtTop => format!("{element} opens a page that does not open at its top"),
        Rule::TapLost => format!(
            "the page takes no tap while the view changes, for {amount} ms; give the root no view-transition-name and ::view-transition no pointer events"
        ),
        Rule::SignInPage => "the page asks for a sign-in".to_owned(),
        Rule::ListBlanked => format!("{element} goes blank although the step changes one row at most"),
        Rule::EntranceAgain => format!("{element} enters again on a return and is pale for {amount} ms"),
        Rule::RebuiltAtStart => format!("{element} is built again while the page starts"),
        Rule::SentEmpty => "the page is sent with an empty main".to_owned(),
        Rule::StepBack => "words that the sent page shows are gone while the data loads".to_owned(),
        Rule::SentUnread => "not checked: the page as it is sent, which its policy does not let the program read".to_owned(),
        Rule::TabsNoRole => format!(
            "not checked: {element} works as a tab and has no role tab, so a return to its view is not judged"
        ),
        Rule::TwoWindows => format!("{element} is one of {amount} windows that are open at once"),
        Rule::LowAction => format!(
            "{element} is the main button of a window and lies {amount} px below the first view"
        ),
        Rule::FoldHeader => format!(
            "{element} folds its section, which opens only from its small button; make the whole header the button"
        ),
    }
}
