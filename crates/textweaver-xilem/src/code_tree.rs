//! The Morse code tree in the textweaver app (beta 7, plan task 3.6): the
//! tree's dialog and its drawing.
//!
//! - **The dialog** ([`card`]) is the app's list of six rows, as every app
//!   list is shown (a [`ChoiceList`] tagged [`LIST`]), then a legend in
//!   words, then the drawing, then Zoom in, Zoom out, the view button and
//!   Close. It fills the window ([`Modal::with_fill`]); from
//!   [`SIDE_BY_SIDE_WIDTH`] the rows and the legend sit in a column beside
//!   the drawing ([`TreeCard`]), in the same focus order. The focus starts
//!   in the rows, which are the same as in the terminal reader and are
//!   enough without the drawing.
//! - **The drawing** ([`CodeTree`]) draws the tree of the view the app
//!   gives ([`App::cw_tree_view`]): left to right (the start at the left,
//!   each node one column to the right of its parent, a dit child above a
//!   dah child) or top down (the start on top, dit left of dah), as the
//!   setting says or, automatically, whichever gives larger circles. A
//!   parent sits midway between its children. Dit lines are dotted and
//!   thin, dah lines solid and half again as wide, both in the text color:
//!   no meaning is carried by a hue.
//! - **Its size.** The whole tree in view at the largest cell from 24 to
//!   96 pixels that fits (else 24, scrolling with the place), or following
//!   the place at a zoom from 75 to 300 percent of 32 pixels, keeping the
//!   place and the two levels after it in view. Page Up, Page Down, End,
//!   the app's text size keys, Control with the wheel and the buttons
//!   change it ([`App::cw_tree_size`]).
//! - **To a screen reader** the drawing is a tree named "Morse code tree,
//!   drawing". Each node is a tree item with the node's line as its name,
//!   its depth as its level, "Dit branch from N." as its description, its
//!   place among its parent's children, and, when it has a child, the
//!   expanded state (always expanded: nothing collapses). The place is the
//!   selected item and the active descendant.
//! - **Keys in the drawing:** Up or the left bracket is dit, Down or the
//!   right bracket is dah, Left or Backspace is back, Home is the start,
//!   Enter or Space says the place, any other character finds it, Escape
//!   closes; Page Up zooms in, Page Down out, End switches between the
//!   whole tree and following the place. The wheel scrolls; with Shift,
//!   across; with Control, it zooms. A click on a node, or a screen reader's Click or Focus on its
//!   item, goes to it.

use masonry::accesskit::{Action, Node, NodeId, Role};
use masonry::core::keyboard::{Key, KeyState, KeyboardEvent, NamedKey};
use masonry::core::{
    AccessCtx, AccessEvent, BrushIndex, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget,
    PaintCtx, PointerButtonEvent, PointerEvent, PointerScrollEvent, PropertiesMut, PropertiesRef,
    RegisterCtx, StyleProperty, TextEvent, Update, UpdateCtx, Widget, WidgetId, WidgetMut,
    WidgetPod, WidgetTag, render_text,
};
use masonry::dpi::{LogicalPosition, PhysicalPosition};
use masonry::imaging::Painter;
use masonry::kurbo::{Affine, Axis, Circle, Line, Point, Rect, Size, Stroke, Vec2};
use masonry::layout::{LayoutSize, LenReq, Length};
use masonry::parley::Layout;
use masonry::parley::style::FontFamily;
use masonry::properties::LineBreaking;
use textweaver_app::keymap::{KeyChord, Platform};
use textweaver_app::store::{CwTreeDirection, CwTreeViewMode};
use textweaver_app::{App, Code, CwTreeFit, CwTreeMove, CwTreeSize, Symbol};

use crate::dialog::{self, ChoiceList, Modal};
use crate::gui::{LIST, LIST_TITLE};
use crate::theme::{self, Palette};
use crate::widgets::ActionButton;

/// The drawing's tag in the window.
pub const CODE_TREE: WidgetTag<CodeTree> = WidgetTag::named("tw-code-tree");

/// The standard cell, in pixels: the size at zoom 100 percent, and the
/// smallest before the views of beta 7's wave 4.
pub const MIN_CELL: f64 = 32.0;

/// The largest cell before the views of beta 7's wave 4, in pixels; kept
/// for [`cells_at`].
pub const MAX_CELL: f64 = 56.0;

/// The floor of a cell, in pixels: below it a node's letter cannot be
/// read, so the whole tree stays at this size and scrolls. A node is never
/// a smaller target than this.
pub const FLOOR_CELL: f64 = 24.0;

/// The largest cell of the whole-tree view, in pixels: 300 percent of
/// [`MIN_CELL`], the largest zoom.
pub const WHOLE_MAX_CELL: f64 = 96.0;

/// The width of the drawing's dialog, in pixels before the text scale,
/// from which the rows and the legend sit in a column beside the drawing.
pub const SIDE_BY_SIDE_WIDTH: f64 = 900.0;

/// Which way the drawing runs, as picked for the room it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Left to right: a node's column is its depth, dit above dah.
    Across,
    /// Top down: a node's row is its depth, dit left of dah.
    Down,
}

/// How big the tree is: its leaves (the rows of the across direction, each
/// code that ends a branch) and its levels (the columns of the across
/// direction, the depth plus one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    /// The leaves, in cells.
    pub leaves: f64,
    /// The levels.
    pub levels: usize,
}

/// The room along the leaves and along the levels, in `dir`.
fn axes(room: Size, dir: Direction) -> (f64, f64) {
    match dir {
        Direction::Across => (room.height, room.width),
        Direction::Down => (room.width, room.height),
    }
}

/// The largest cell at which every leaf and level fits in `room`, with no
/// floor and no ceiling.
pub fn fitting_cell(room: Size, extent: Extent, dir: Direction) -> f64 {
    let (leaf_room, level_room) = axes(room, dir);
    let leaves = extent.leaves.max(1.0);
    let levels = extent.levels.max(1) as f64;
    (leaf_room / leaves).min(level_room / levels).max(0.0)
}

/// The whole-tree cell for `room` at the text scale `scale`: the largest
/// from [`FLOOR_CELL`] to [`WHOLE_MAX_CELL`] at which everything fits, and
/// whether it fits. When even the floor does not fit, the floor, and
/// `false`: the drawing then scrolls with the place.
pub fn whole_cell(room: Size, extent: Extent, dir: Direction, scale: f64) -> (f64, bool) {
    let (floor, ceiling) = (FLOOR_CELL * scale, WHOLE_MAX_CELL * scale);
    let raw = fitting_cell(room, extent, dir);
    if raw < floor {
        (floor, false)
    } else {
        (raw.min(ceiling), true)
    }
}

/// The direction to draw in: the one chosen, or for automatic the one
/// whose whole-tree cell is larger in `room` (left to right on a tie).
pub fn pick_direction(choice: CwTreeDirection, room: Size, extent: Extent) -> Direction {
    match choice {
        CwTreeDirection::Across => Direction::Across,
        CwTreeDirection::Down => Direction::Down,
        CwTreeDirection::Auto => {
            let across = fitting_cell(room, extent, Direction::Across);
            let down = fitting_cell(room, extent, Direction::Down);
            if down > across {
                Direction::Down
            } else {
                Direction::Across
            }
        }
    }
}

/// The follow view's cell at `zoom` percent and the text scale `scale`.
pub fn zoom_cell(zoom: u16, scale: f64) -> f64 {
    MIN_CELL * scale * f64::from(zoom) / 100.0
}

/// `cell` as a percent of the standard cell at the text scale `scale`.
pub fn cell_percent(cell: f64, scale: f64) -> u16 {
    let p = (cell / (MIN_CELL * scale) * 100.0).round();
    p.clamp(0.0, f64::from(u16::MAX)) as u16
}

/// The distance between two levels: the room shared out among the levels,
/// held between one cell and three, in both directions.
pub fn level_step(cell: f64, level_room: f64, levels: usize) -> f64 {
    (level_room / levels.max(1) as f64).clamp(cell, cell * 3.0)
}

/// Where the drawing is laid out: its direction, the cell (the distance
/// between two leaves) and the step between two levels, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    /// Which way it runs.
    pub dir: Direction,
    /// The cell.
    pub cell: f64,
    /// The step between levels.
    pub step: f64,
}

impl Geometry {
    /// The center of a node at `at` (its level and its leaf position), in
    /// the drawing's own pixels before it scrolls. Pure.
    pub fn center(&self, at: (usize, f64)) -> Point {
        let along_levels = self.step / 2.0 + at.0 as f64 * self.step;
        let along_leaves = self.cell / 2.0 + at.1 * self.cell;
        match self.dir {
            Direction::Across => Point::new(along_levels, along_leaves),
            Direction::Down => Point::new(along_leaves, along_levels),
        }
    }

    /// The size of everything drawn.
    pub fn content(&self, extent: Extent) -> Size {
        let levels = extent.levels.max(1) as f64 * self.step;
        let leaves = extent.leaves.max(1.0) * self.cell;
        match self.dir {
            Direction::Across => Size::new(levels, leaves),
            Direction::Down => Size::new(leaves, levels),
        }
    }
}

/// How far the drawing scrolls (left and top), so the place at `place`
/// and, when they fit, the two levels after it are in `room`; else the
/// place and one level; else the place alone, centered. Each way is taken
/// on its own: across the levels and across the leaves. `now` is the
/// scroll before; it moves only as far as it must. Pure.
pub fn follow_scroll(
    nodes: &[Item],
    place: usize,
    geo: Geometry,
    extent: Extent,
    room: Size,
    now: Vec2,
) -> Vec2 {
    let content = geo.content(extent);
    let depth = nodes[place].at.0;
    // The place's descendants within `k` levels, the place included.
    let within = |k: usize| -> Vec<Point> {
        let mut out = vec![geo.center(nodes[place].at)];
        for (i, n) in nodes.iter().enumerate() {
            if n.at.0 > depth && n.at.0 <= depth + k && descends(nodes, i, place) {
                out.push(geo.center(n.at));
            }
        }
        out
    };
    let sets = [within(2), within(1), within(0)];
    let half = geo.cell / 2.0;
    let axis = |get: fn(Point) -> f64, room: f64, now: f64, content: f64| -> f64 {
        let max = (content - room).max(0.0);
        let c = get(geo.center(nodes[place].at));
        for set in &sets {
            let lo = set.iter().map(|p| get(*p)).fold(f64::INFINITY, f64::min) - half;
            let hi = set
                .iter()
                .map(|p| get(*p))
                .fold(f64::NEG_INFINITY, f64::max)
                + half;
            if hi - lo <= room {
                let off = if lo < now {
                    lo
                } else if hi > now + room {
                    hi - room
                } else {
                    now
                };
                return off.clamp(0.0, max);
            }
        }
        // Not even the place fits: it is centered.
        c - room / 2.0
    };
    let x = axis(|p| p.x, room.width, now.x, content.width);
    let y = axis(|p| p.y, room.height, now.y, content.height);
    Vec2::new(x, y)
}

/// True when node `i` is `ancestor` or below it.
fn descends(nodes: &[Item], mut i: usize, ancestor: usize) -> bool {
    loop {
        if i == ancestor {
            return true;
        }
        match nodes[i].parent {
            Some(p) => i = p,
            None => return false,
        }
    }
}

/// What the drawing tells the driver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeTreeAction {
    /// A move, for [`App::cw_tree_do`].
    Move(CwTreeMove),
    /// Escape in the drawing: the dialog closes.
    Close,
    /// Page Up, Page Down or End, or Control with the wheel: a change of
    /// the drawing's size, for [`App::cw_tree_size`].
    Size(CwTreeSize),
    /// A chord with the command key, or a function key: the driver looks
    /// it up in the keymap as the rows' chords are (the text size keys
    /// zoom the drawing; Help repeats the opening).
    Chord(KeyChord),
}

/// The only two inks the drawing uses, both from the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// The theme's text color.
    Text,
    /// The theme's background color.
    Background,
}

/// A node's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A node that holds an entry.
    Circle,
    /// An empty node, or one not in the lesson.
    SmallCircle,
    /// The start.
    Square,
}

/// What `paint` draws, in order, as a test reads it.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawn {
    /// The line to node `to` from its parent.
    Edge {
        /// The node the line leads to.
        to: usize,
        /// The line leads to a dah child.
        dah: bool,
        /// The line is dotted.
        dotted: bool,
        /// Its width in pixels.
        width: f64,
        /// Its ink.
        ink: Ink,
    },
    /// A node.
    Node {
        /// The node, by index.
        node: usize,
        /// Its shape.
        shape: Shape,
        /// What the shape is filled with.
        fill: Ink,
        /// The ink of the character inside, if any.
        glyph: Option<Ink>,
        /// Rings around it: one for the place, one more for the last keyed.
        rings: u8,
        /// Its outline's ink.
        outline: Ink,
    },
}

/// One node as drawn and as a tree item.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Its code.
    pub code: Code,
    /// What its circle holds: its first entry, or nothing.
    pub mark: String,
    /// Its line, as said: the tree item's name.
    pub name: String,
    /// "Dit branch from N.": the tree item's description; empty for the
    /// start.
    pub description: String,
    /// Its level as AccessKit takes it: its depth from 0, the start at 0.
    /// AccessKit's level is zero-based and the Windows adapter adds one,
    /// so UI Automation reports the start as level 1.
    pub level: usize,
    /// Its parent, by index.
    pub parent: Option<usize>,
    /// True when it has a child either way.
    pub has_children: bool,
    /// Its place among its parent's children, from 0, and their count.
    pub position: usize,
    /// How many children its parent has.
    pub siblings: usize,
    /// Its column (its depth from 0) and its row, in cells.
    pub at: (usize, f64),
}

/// The drawing's data, from the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// The nodes, in walking order: a node, its dit side, its dah side.
    pub nodes: Vec<Item>,
    /// The node of the place, or the deepest node on a keyed path.
    pub place: Option<usize>,
    /// The node last reached by the Morse key.
    pub last: Option<usize>,
    /// The rows the drawing spans, in cells.
    pub rows: f64,
    /// The columns it spans.
    pub cols: usize,
    /// The view: the whole tree, or following the place
    /// (`[speech.cw] tree_view`).
    pub view: CwTreeViewMode,
    /// The zoom of the follow view, in percent (`[speech.cw] tree_zoom`).
    pub zoom: u16,
    /// The direction chosen (`[speech.cw] tree_direction`).
    pub direction: CwTreeDirection,
}

impl Snapshot {
    /// The tree's leaves and levels.
    pub fn extent(&self) -> Extent {
        Extent {
            leaves: self.rows,
            levels: self.cols,
        }
    }
}

/// Where each node of `tree` goes, in its walking order: its column (its
/// depth) and its row in cells. Each node without a child takes the next
/// row in walking order, so a dit side is above a dah side, and a parent
/// sits midway between its first and last child. Pure: no window.
pub fn place(tree: &textweaver_app::CodeTree) -> Vec<(usize, f64)> {
    fn visit(tree: &textweaver_app::CodeTree, i: usize, next: &mut f64, out: &mut [(usize, f64)]) {
        let n = &tree.nodes()[i];
        let kids: Vec<usize> = [n.dit, n.dah].into_iter().flatten().collect();
        let row = if kids.is_empty() {
            let r = *next;
            *next += 1.0;
            r
        } else {
            for &k in &kids {
                visit(tree, k, next, out);
            }
            let first = out[kids[0]].1;
            let last = out[kids[kids.len() - 1]].1;
            (first + last) / 2.0
        };
        out[i] = (n.code.elements(), row);
    }
    let mut out = vec![(0, 0.0); tree.nodes().len()];
    if !out.is_empty() {
        let mut next = 0.0;
        visit(tree, 0, &mut next, &mut out);
    }
    out
}

/// The drawing's data for the tree the app shows; `None` when the tree is
/// not the list shown.
pub fn snapshot(app: &App) -> Option<Snapshot> {
    let view = app.cw_tree_view()?;
    let tree = view.tree;
    let placed = place(tree);
    let mut nodes = Vec::with_capacity(tree.nodes().len());
    for (i, n) in tree.nodes().iter().enumerate() {
        let mark = match n.entries.first() {
            Some(Symbol::Char(c)) => c.to_uppercase().collect(),
            Some(Symbol::Prosign(p)) => (*p).to_owned(),
            None => String::new(),
        };
        let (position, siblings) = match n.parent.map(|p| &tree.nodes()[p]) {
            Some(p) => {
                let kids: Vec<usize> = [p.dit, p.dah].into_iter().flatten().collect();
                (kids.iter().position(|&k| k == i).unwrap_or(0), kids.len())
            }
            None => (0, 1),
        };
        nodes.push(Item {
            code: n.code,
            mark,
            name: app.cw_tree_line(n.code),
            description: app.cw_tree_branch(n.code),
            level: n.code.elements(),
            parent: n.parent,
            has_children: n.has_children(),
            position,
            siblings,
            at: placed[i],
        });
    }
    let place = Some(
        tree.index(view.at)
            .unwrap_or_else(|| tree.index(tree.deepest_on(view.at).code).unwrap_or(0)),
    );
    let last = view.last_keyed.and_then(|c| tree.index(c));
    let rows = placed.iter().map(|(_, r)| *r).fold(0.0, f64::max) + 1.0;
    let cw = &app.settings().speech.cw;
    Some(Snapshot {
        nodes,
        place,
        last,
        rows,
        cols: tree.depth() + 1,
        view: cw.tree_view,
        zoom: cw.tree_zoom,
        direction: cw.tree_direction,
    })
}

/// The drawing follows the tree the app shows, as the window's
/// `sync_list` runs it after the rows, and the view button names what it
/// would do now. Nothing when no drawing is open.
pub fn follow(app: &App, host: &mut impl crate::gui::Host) {
    let Some(s) = snapshot(app) else {
        return;
    };
    if host.id_of(CODE_TREE).is_none() {
        return;
    }
    let label = view_button_label(app, s.view);
    host.edit(CODE_TREE, |mut w| CodeTree::set_snapshot(&mut w, s));
    if host.id_of(TREE_VIEW).is_some() {
        host.edit(TREE_VIEW, |mut b| ActionButton::set_label(&mut b, label));
    }
}

/// The view button's name: what it would do from `view`.
fn view_button_label(app: &App, view: CwTreeViewMode) -> String {
    app.catalog().tr(match view {
        CwTreeViewMode::Whole => "cw-tree-button-follow",
        CwTreeViewMode::Follow => "cw-tree-button-whole",
    })
}

/// What the drawing has in view at the whole-tree size, for
/// [`App::cw_tree_size`]: from the drawing when it is open, else the
/// standard size, in view.
pub fn fit_of(host: &mut impl crate::gui::Host) -> CwTreeFit {
    if host.id_of(CODE_TREE).is_none() {
        return CwTreeFit {
            percent: 100,
            fits: true,
        };
    }
    host.edit(CODE_TREE, |w| w.widget.fit())
}

/// True once after the open drawing's whole tree, in view, stopped fitting
/// ([`CodeTree::take_scroll_news`]); false when no drawing is open.
pub fn scroll_news(host: &mut impl crate::gui::Host) -> bool {
    if host.id_of(CODE_TREE).is_none() {
        return false;
    }
    host.edit(CODE_TREE, |mut w| CodeTree::take_scroll_news(&mut w))
}

/// The drawing of the code tree.
pub struct CodeTree {
    snap: Snapshot,
    name: String,
    palette: Palette,
    /// Each node's accessibility node.
    ids: Vec<NodeId>,
    /// Each node's mark, laid out; rebuilt in `layout` when the cell
    /// changes or the data does.
    layouts: Vec<Option<Layout<BrushIndex>>>,
    /// The cell (between two leaves) and the step between two levels, in
    /// pixels, and the direction, as last laid out.
    cell: f64,
    col_w: f64,
    dir: Direction,
    /// The drawing scrolled out of view at the top, in pixels; negative
    /// when it is moved down to sit in the middle of its room.
    top: f64,
    /// The drawing scrolled out of view at the left, in pixels; negative
    /// when it is moved right to sit in the middle.
    left: f64,
    /// The whole-tree size in the room as last laid out.
    fit: CwTreeFit,
    /// Whether the whole tree fit at the last layout; `None` before the
    /// first.
    last_fits: Option<bool>,
    /// The whole tree, in view, has just stopped fitting (on opening or
    /// after a resize): the driver says so once ([`take_scroll_news`]).
    scroll_news: bool,
    focused: bool,
}

/// The smallest and largest cell at the interface text scale `scale`
/// (Windows' Text size, [`theme::text_scale`]), as every interface size
/// is scaled ([`theme::ui_size`]).
pub fn cells_at(scale: f64) -> (f64, f64) {
    (MIN_CELL * scale, MAX_CELL * scale)
}

/// The cells at the interface text scale in effect.
fn cells() -> (f64, f64) {
    cells_at(f64::from(theme::text_scale()))
}

impl CodeTree {
    /// The drawing of `snap`, named `name` for screen readers.
    pub fn new(snap: Snapshot, name: impl Into<String>, palette: Palette) -> Self {
        let n = snap.nodes.len();
        CodeTree {
            snap,
            name: name.into(),
            palette,
            ids: Vec::new(),
            layouts: vec![None; n],
            cell: cells().0,
            col_w: cells().0,
            dir: Direction::Across,
            top: 0.0,
            left: 0.0,
            fit: CwTreeFit {
                percent: 100,
                fits: true,
            },
            last_fits: None,
            scroll_news: false,
            focused: false,
        }
    }

    /// True once after the whole tree in view stopped fitting at a
    /// layout (the first one, or a resize); a change of view does not
    /// count, since the app says its own.
    pub fn take_scroll_news(this: &mut WidgetMut<'_, Self>) -> bool {
        std::mem::take(&mut this.widget.scroll_news)
    }

    /// What the drawing has in view at the whole-tree size, as last laid
    /// out.
    pub fn fit(&self) -> CwTreeFit {
        self.fit
    }

    /// The direction the drawing runs in, as last laid out.
    pub fn direction(&self) -> Direction {
        self.dir
    }

    /// The cell, in pixels, as last laid out.
    pub fn cell(&self) -> f64 {
        self.cell
    }

    /// The geometry as last laid out.
    fn geometry(&self) -> Geometry {
        Geometry {
            dir: self.dir,
            cell: self.cell,
            step: self.col_w,
        }
    }

    /// Lays the drawing out in `size` (pure but for the widget's own
    /// fields): the direction, the whole-tree size, the cell of the view,
    /// and the scroll.
    fn arrange(&mut self, size: Size, scale: f64) {
        let extent = self.snap.extent();
        let dir = pick_direction(self.snap.direction, size, extent);
        let (whole, fits) = whole_cell(size, extent, dir, scale);
        self.fit = CwTreeFit {
            percent: cell_percent(whole, scale),
            fits,
        };
        // Said once for each change to not fitting, never per frame. An
        // empty room (a dialog not yet given its size) is no change.
        if !size.is_zero_area() {
            if !fits && self.last_fits != Some(false) && self.snap.view == CwTreeViewMode::Whole {
                self.scroll_news = true;
            }
            self.last_fits = Some(fits);
        }
        let cell = match self.snap.view {
            CwTreeViewMode::Whole => whole,
            CwTreeViewMode::Follow => zoom_cell(self.snap.zoom, scale),
        };
        let (_, level_room) = axes(size, dir);
        self.dir = dir;
        self.cell = cell;
        self.col_w = level_step(cell, level_room, extent.levels);
        self.scroll_to_place(size);
    }

    /// The data drawn.
    pub fn snapshot(&self) -> &Snapshot {
        &self.snap
    }

    /// Draws `snap` instead.
    pub fn set_snapshot(this: &mut WidgetMut<'_, Self>, snap: Snapshot) {
        if this.widget.snap == snap {
            return;
        }
        let n = snap.nodes.len();
        this.widget.snap = snap;
        this.widget.layouts = vec![None; n];
        this.ctx.request_layout();
        this.ctx.request_render();
        this.ctx.request_accessibility_update();
    }

    /// The center of node `i`, in the widget's own pixels.
    fn center(&self, i: usize) -> Point {
        let c = self.geometry().center(self.snap.nodes[i].at);
        Point::new(c.x - self.left, c.y - self.top)
    }

    /// The node whose circle holds `p`, if any.
    pub fn node_at(&self, p: Point) -> Option<usize> {
        let r = self.target_radius();
        (0..self.snap.nodes.len()).find(|&i| self.center(i).distance(p) <= r)
    }

    /// Half a node's target, for a click and a screen reader's bounds:
    /// nine tenths of the cell, never under [`FLOOR_CELL`] across.
    fn target_radius(&self) -> f64 {
        (self.cell * 0.45).max(FLOOR_CELL * f64::from(theme::text_scale()) / 2.0)
    }

    /// A dit line's width, and every outline's.
    fn thin(&self) -> f64 {
        (self.cell / 16.0).max(1.5)
    }

    /// What `paint` draws, in order: every line, under the nodes, then
    /// every node. A dit line is dotted and thin, a dah line solid and
    /// half again as wide; both in the text ink. The place is filled with
    /// the text ink, its character in the background ink, with one ring;
    /// the last keyed node has two rings. No mark is a hue.
    pub fn plan(&self) -> Vec<Drawn> {
        let thin = self.thin();
        let mut out = Vec::new();
        for (i, n) in self.snap.nodes.iter().enumerate() {
            if n.parent.is_none() {
                continue;
            }
            let dah = n.code.is_dah(n.code.elements() - 1);
            out.push(Drawn::Edge {
                to: i,
                dah,
                dotted: !dah,
                width: if dah { thin * 1.5 } else { thin },
                ink: Ink::Text,
            });
        }
        for (i, n) in self.snap.nodes.iter().enumerate() {
            let here = self.snap.place == Some(i);
            let shape = if n.parent.is_none() {
                Shape::Square
            } else if n.mark.is_empty() {
                Shape::SmallCircle
            } else {
                Shape::Circle
            };
            let (fill, fg) = if here {
                (Ink::Text, Ink::Background)
            } else {
                (Ink::Background, Ink::Text)
            };
            let rings = if self.snap.last == Some(i) {
                2
            } else {
                u8::from(here)
            };
            out.push(Drawn::Node {
                node: i,
                shape,
                fill,
                glyph: (!n.mark.is_empty()).then_some(fg),
                rings,
                outline: Ink::Text,
            });
        }
        out
    }

    /// The size of everything drawn.
    fn content(&self) -> Size {
        self.geometry().content(self.snap.extent())
    }

    /// Scrolls for the view: the whole tree when it fits sits in the
    /// middle of its room and does not scroll; otherwise the place and the
    /// levels after it stay in view ([`follow_scroll`]).
    fn scroll_to_place(&mut self, size: Size) {
        let content = self.content();
        let whole = self.snap.view == CwTreeViewMode::Whole && self.fit.fits;
        match self.snap.place {
            Some(i) if !whole && i < self.snap.nodes.len() => {
                let now = Vec2::new(self.left.max(0.0), self.top.max(0.0));
                let off = follow_scroll(
                    &self.snap.nodes,
                    i,
                    self.geometry(),
                    self.snap.extent(),
                    size,
                    now,
                );
                self.left = off.x;
                self.top = off.y;
                // An axis with room to spare sits in the middle.
                if content.width <= size.width {
                    self.left = (content.width - size.width) / 2.0;
                }
                if content.height <= size.height {
                    self.top = (content.height - size.height) / 2.0;
                }
            }
            _ => {
                // In the middle where there is room to spare; else from
                // the start.
                self.left = ((content.width - size.width) / 2.0).min(0.0);
                self.top = ((content.height - size.height) / 2.0).min(0.0);
            }
        }
    }

    /// Scrolls by `delta` pixels, within the drawing.
    fn scroll_by(&mut self, delta: Vec2, size: Size) {
        let content = self.content();
        let max = Vec2::new(
            (content.width - size.width).max(0.0),
            (content.height - size.height).max(0.0),
        );
        if max.x > 0.0 {
            self.left = (self.left - delta.x).clamp(0.0, max.x);
        }
        if max.y > 0.0 {
            self.top = (self.top - delta.y).clamp(0.0, max.y);
        }
    }
}

/// A key in the drawing, as a move: `None` for a key it leaves alone.
pub fn key_move(key: &Key) -> Option<CodeTreeAction> {
    use CodeTreeAction::{Close, Move, Size};
    Some(match key {
        Key::Named(NamedKey::PageUp) => Size(CwTreeSize::Larger),
        Key::Named(NamedKey::PageDown) => Size(CwTreeSize::Smaller),
        Key::Named(NamedKey::End) => Size(CwTreeSize::Switch),
        Key::Named(NamedKey::ArrowUp) => Move(CwTreeMove::Dit),
        Key::Named(NamedKey::ArrowDown) => Move(CwTreeMove::Dah),
        Key::Named(NamedKey::ArrowLeft | NamedKey::Backspace) => Move(CwTreeMove::Back),
        Key::Named(NamedKey::Home) => Move(CwTreeMove::Start),
        Key::Named(NamedKey::Enter) => Move(CwTreeMove::Again),
        Key::Named(NamedKey::Escape) => Close,
        Key::Character(s) => match s.chars().next()? {
            '[' => Move(CwTreeMove::Dit),
            ']' => Move(CwTreeMove::Dah),
            ' ' => Move(CwTreeMove::Again),
            c if !c.is_control() => Move(CwTreeMove::Find(c)),
            _ => return None,
        },
        _ => return None,
    })
}

impl Widget for CodeTree {
    type Action = CodeTreeAction;

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::FocusChanged(f) = event {
            self.focused = *f;
            ctx.request_render();
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let TextEvent::Keyboard(k) = event else {
            return;
        };
        if k.state != KeyState::Down {
            return;
        }
        let platform = Platform::current();
        let command = crate::keys::is_command(k.modifiers, platform);
        let function = matches!(&k.key, Key::Named(n) if crate::keys::is_function_key(n));
        // Chords go to the driver as the rows send theirs, so the app's
        // text size keys zoom the drawing and its Help key works here too.
        if (command || function)
            && !k.is_composing
            && let Some(chord) = crate::keys::chord(k, platform)
        {
            ctx.submit_action::<CodeTreeAction>(CodeTreeAction::Chord(chord));
            ctx.set_handled();
            return;
        }
        if k.modifiers.ctrl() || k.modifiers.alt() || k.modifiers.meta() {
            return;
        }
        if let Some(action) = key_move(&k.key) {
            ctx.submit_action::<CodeTreeAction>(action);
            ctx.set_handled();
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                ctx.request_focus();
                let local = ctx.local_position(state.position);
                if let Some(i) = self.node_at(local) {
                    let code = self.snap.nodes[i].code;
                    ctx.submit_action::<CodeTreeAction>(CodeTreeAction::Move(CwTreeMove::To(code)));
                }
                ctx.set_handled();
            }
            PointerEvent::Scroll(PointerScrollEvent { delta, state, .. }) => {
                let scale = ctx.scale_factor();
                let px = delta.to_pixel_delta(
                    PhysicalPosition::new(self.cell * scale, self.cell * scale),
                    PhysicalPosition::new(self.cell * 8.0 * scale, self.cell * 8.0 * scale),
                );
                let LogicalPosition { x, y } = px.to_logical::<f64>(scale);
                // Control with the wheel zooms: away from you is larger.
                if state.modifiers.ctrl() {
                    if y != 0.0 {
                        let op = if y > 0.0 {
                            CwTreeSize::Larger
                        } else {
                            CwTreeSize::Smaller
                        };
                        ctx.submit_action::<CodeTreeAction>(CodeTreeAction::Size(op));
                    }
                    ctx.set_handled();
                    return;
                }
                // Shift with the wheel scrolls across.
                let delta = if state.modifiers.shift() && x == 0.0 {
                    Vec2::new(y, 0.0)
                } else {
                    Vec2::new(x, y)
                };
                let size = ctx.content_box().size();
                self.scroll_by(delta, size);
                ctx.request_render();
                ctx.request_accessibility_update();
                ctx.set_handled();
            }
            _ => {}
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        let Some(node) = event.node else {
            return;
        };
        let Some(i) = self.ids.iter().position(|id| *id == node) else {
            return;
        };
        let Some(n) = self.snap.nodes.get(i) else {
            return;
        };
        // A screen reader focusing the place itself moves nothing.
        let moves = match event.action {
            Action::Click => true,
            Action::Focus => self.snap.place != Some(i),
            _ => false,
        };
        if moves {
            ctx.submit_action::<CodeTreeAction>(CodeTreeAction::Move(CwTreeMove::To(n.code)));
            ctx.set_handled();
        }
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross: Option<Length>,
    ) -> Length {
        let (min, max) = cells();
        match axis {
            Axis::Horizontal => match len_req {
                LenReq::FitContent(space) => space,
                _ => Length::px(self.snap.cols as f64 * max),
            },
            Axis::Vertical => Length::px((self.snap.rows * min).min(min * 10.0)),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let before = self.cell;
        self.arrange(size, f64::from(theme::text_scale()));
        let cell = self.cell;
        if (cell - before).abs() > 0.5 {
            self.layouts.iter_mut().for_each(|l| *l = None);
        }
        let (fcx, lcx) = ctx.text_contexts();
        for (i, n) in self.snap.nodes.iter().enumerate() {
            if self.layouts[i].is_some() || n.mark.is_empty() {
                continue;
            }
            // A prosign's letters in smaller type.
            let size = if n.mark.chars().count() > 1 {
                cell * 0.28
            } else {
                cell * 0.45
            };
            let mut b = lcx.ranged_builder(fcx, &n.mark, 1.0, true);
            b.push_default(StyleProperty::FontFamily(FontFamily::Source(
                crate::fonts::DEFAULT_STACK.into(),
            )));
            b.push_default(StyleProperty::FontSize(size as f32));
            b.push_default(StyleProperty::FontWeight(masonry::parley::FontWeight::BOLD));
            b.push_default(StyleProperty::Brush(BrushIndex(0)));
            let mut l = b.build(&n.mark);
            l.break_all_lines(None);
            self.layouts[i] = Some(l);
        }
        ctx.set_clip_path(size.to_rect());
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let p = &self.palette;
        let ink = |i: Ink| match i {
            Ink::Text => theme::color(p.text),
            Ink::Background => theme::color(p.background),
        };
        let size = ctx.content_box().size();
        let thin = self.thin();
        for d in self.plan() {
            match d {
                Drawn::Edge {
                    to,
                    dotted,
                    width,
                    ink: i,
                    ..
                } => {
                    let Some(parent) = self.snap.nodes[to].parent else {
                        continue;
                    };
                    let line = Line::new(self.center(parent), self.center(to));
                    let stroke = if dotted {
                        Stroke::new(width).with_dashes(0.0, [width, width * 2.5])
                    } else {
                        Stroke::new(width)
                    };
                    painter.stroke(line, &stroke, ink(i)).draw();
                }
                Drawn::Node {
                    node,
                    shape,
                    fill,
                    glyph,
                    rings,
                    outline,
                } => {
                    let c = self.center(node);
                    if c.y < -self.cell
                        || c.y > size.height + self.cell
                        || c.x < -self.cell
                        || c.x > size.width + self.cell
                    {
                        continue;
                    }
                    let r = match shape {
                        Shape::SmallCircle => self.cell * 0.22,
                        _ => self.cell * 0.38,
                    };
                    if shape == Shape::Square {
                        let sq = Rect::from_center_size(c, Size::new(r * 1.6, r * 1.6));
                        painter.fill(sq, ink(fill)).draw();
                        painter.stroke(sq, &Stroke::new(thin), ink(outline)).draw();
                    } else {
                        let circle = Circle::new(c, r);
                        painter.fill(circle, ink(fill)).draw();
                        painter
                            .stroke(circle, &Stroke::new(thin), ink(outline))
                            .draw();
                    }
                    for k in 1..=rings {
                        let ring = Circle::new(c, r + thin * 2.0 * f64::from(k));
                        painter
                            .stroke(ring, &Stroke::new(thin), ink(outline))
                            .draw();
                    }
                    if let (Some(g), Some(l)) = (glyph, &self.layouts[node]) {
                        let at = Vec2::new(
                            c.x - f64::from(l.width()) / 2.0,
                            c.y - f64::from(l.height()) / 2.0,
                        );
                        render_text(painter, Affine::translate(at), l, &[ink(g).into()], true);
                    }
                }
            }
        }
        if self.focused {
            theme::paint_ring_inside(painter, size.to_rect(), theme::RADIUS, p);
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Tree
    }

    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_label(self.name.as_str());
        node.clear_clips_children();
        let n = self.snap.nodes.len();
        while self.ids.len() < n {
            self.ids.push(AccessCtx::next_node_id());
        }
        let r = self.target_radius();
        for (i, d) in self.snap.nodes.iter().enumerate() {
            let mut item = Node::new(Role::TreeItem);
            item.set_label(d.name.as_str());
            if !d.description.is_empty() {
                item.set_description(d.description.as_str());
            }
            item.set_level(d.level);
            if d.has_children {
                // Nothing in the drawing collapses.
                item.set_expanded(true);
            }
            item.set_position_in_set(d.position);
            item.set_size_of_set(d.siblings);
            item.set_selected(self.snap.place == Some(i));
            item.add_action(Action::Focus);
            item.add_action(Action::Click);
            let c = self.center(i);
            item.set_bounds(masonry::accesskit::Rect::new(
                c.x - r,
                c.y - r,
                c.x + r,
                c.y + r,
            ));
            ctx.tree_update().nodes.push((self.ids[i], item));
        }
        node.set_children(self.ids[..n].to_vec());
        if let Some(id) = self.snap.place.and_then(|i| self.ids.get(i)) {
            node.set_active_descendant(*id);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn get_debug_text(&self) -> Option<String> {
        Some(self.name.clone())
    }
}

/// The Zoom in button's tag.
pub const TREE_ZOOM_IN: WidgetTag<ActionButton> = WidgetTag::named("tw-code-tree-zoom-in");

/// The Zoom out button's tag.
pub const TREE_ZOOM_OUT: WidgetTag<ActionButton> = WidgetTag::named("tw-code-tree-zoom-out");

/// The view button's tag: "Whole tree" or "Follow my place", for what it
/// would do.
pub const TREE_VIEW: WidgetTag<ActionButton> = WidgetTag::named("tw-code-tree-view");

/// The tree's dialog's arrangement's tag.
pub const TREE_CARD: WidgetTag<TreeCard> = WidgetTag::named("tw-code-tree-card");

/// The change the tree's button `id` makes, if it is one of them.
pub fn button_of(host: &mut impl crate::gui::Host, id: WidgetId) -> Option<CwTreeSize> {
    [
        (TREE_ZOOM_IN, CwTreeSize::Larger),
        (TREE_ZOOM_OUT, CwTreeSize::Smaller),
        (TREE_VIEW, CwTreeSize::Switch),
    ]
    .into_iter()
    .find(|(tag, _)| host.id_of(*tag) == Some(id))
    .map(|(_, op)| op)
}

/// The app command a chord runs, as the size it changes while the tree
/// is drawn: the app's text size commands zoom the drawing there (the
/// driver asks only while the tree's dialog is open, so elsewhere they
/// size the text as always). `None` for every other command.
pub fn size_of_command(action: Option<textweaver_app::keymap::ActionId>) -> Option<CwTreeSize> {
    use textweaver_app::keymap::ActionId;
    match action? {
        ActionId::TextLarger => Some(CwTreeSize::Larger),
        ActionId::TextSmaller => Some(CwTreeSize::Smaller),
        ActionId::TextSizeReset => Some(CwTreeSize::Whole),
        _ => None,
    }
}

/// A key of the rows, as the size it changes while the tree is drawn:
/// Page Up, Page Down and End. The terminal reader, which draws no tree,
/// keeps them as the list's own keys.
pub fn size_of_list_key(k: textweaver_app::ListKey) -> Option<CwTreeSize> {
    use textweaver_app::ListKey;
    match k {
        ListKey::PageUp => Some(CwTreeSize::Larger),
        ListKey::PageDown => Some(CwTreeSize::Smaller),
        ListKey::End => Some(CwTreeSize::Switch),
        _ => None,
    }
}

/// A button of the tree's footer, with its key.
fn tree_button(
    text: String,
    key: textweaver_app::keymap::Key,
    tag: WidgetTag<ActionButton>,
) -> NewWidget<ActionButton> {
    let key = KeyChord::new(key, textweaver_app::keymap::Modifiers::empty());
    NewWidget::new(ActionButton::new(text).with_shortcut(key.to_string())).with_tag(tag)
}

/// The tree's dialog: the six rows (focused, on `selected`), the legend,
/// the drawing, then Zoom in, Zoom out, the view button and Close. It
/// fills the window; from [`SIDE_BY_SIDE_WIDTH`] the rows and the legend
/// sit in a column beside the drawing ([`TreeCard`]). `None` when the
/// tree is not the list shown.
pub fn card(
    p: &Palette,
    app: &App,
    title: &str,
    items: Vec<String>,
    selected: usize,
) -> Option<(NewWidget<dyn Widget>, WidgetId)> {
    let snap = snapshot(app)?;
    let c = app.catalog();
    let list = NewWidget::new(
        ChoiceList::new(title, items, p.clone())
            .with_selected(selected)
            .with_app_keys(true),
    )
    .with_tag(LIST);
    let list_id = list.id();
    let legend = NewWidget::new(crate::gui::label(
        &c.tr("cw-tree-legend"),
        theme::UI_TEXT + 1.0,
        false,
    ))
    .with_props(LineBreaking::WordWrap);
    let view = view_button_label(app, snap.view);
    let drawing =
        NewWidget::new(CodeTree::new(snap, c.tr("cw-tree-drawing"), p.clone())).with_tag(CODE_TREE);
    use textweaver_app::keymap::Key as K;
    // The hint, then the four buttons at the right, wrapping onto a second
    // row in a narrow window rather than leaving it.
    let buttons = crate::bars::Flow::new(vec![
        tree_button(c.tr("cw-tree-button-zoom-in"), K::PageUp, TREE_ZOOM_IN),
        tree_button(c.tr("cw-tree-button-zoom-out"), K::PageDown, TREE_ZOOM_OUT),
        tree_button(view, K::End, TREE_VIEW),
        crate::gui::close_button(&c, None),
    ])
    .with_push_right(0);
    let hint = NewWidget::new(
        crate::gui::label(&c.tr("gui-list-hint"), theme::UI_TEXT, false).accessibility_hidden(true),
    )
    .with_props(LineBreaking::WordWrap);
    let footer = NewWidget::new(
        masonry::widgets::Flex::column()
            .cross_axis_alignment(masonry::properties::types::CrossAxisAlignment::Stretch)
            .with_fixed(hint)
            .with_fixed(NewWidget::new(buttons)),
    );
    let card = TreeCard::new(
        crate::gui::dialog_title(title).with_tag(LIST_TITLE),
        list,
        legend,
        drawing,
        footer,
    );
    let card = NewWidget::new(card)
        .with_tag(TREE_CARD)
        .with_props(dialog::card_props(p));
    let modal = NewWidget::new(Modal::new(card, title, p.clone()).with_fill(true)).erased();
    Some((modal, list_id))
}

/// The width of the column of rows beside the drawing: 40 wide characters
/// of the rows' type and the list's own margins (`chars` measured as the
/// width of 40 of them), at most half of `width`.
pub fn rows_column(width: f64, chars: f64, scale: f64) -> f64 {
    (chars + 32.0 * scale).min(width / 2.0)
}

/// True when the tree's dialog, `width` wide, has the rows in a column
/// beside the drawing.
pub fn side_by_side(width: f64, scale: f64) -> bool {
    width >= SIDE_BY_SIDE_WIDTH * scale
}

/// The tree's dialog's arrangement: the title, the rows, the legend, the
/// drawing and the footer, in that order for the focus and for a screen
/// reader in both shapes. Narrower than [`SIDE_BY_SIDE_WIDTH`], one above
/// the other, the drawing taking the height left; from it, the title, the
/// rows and the legend in a column at the left, the drawing at the right,
/// the full height above the footer.
///
/// Nothing crosses the footer in a short window ([`column_fit`]): the
/// drawing gives way first (in the stacked shape, down to one smallest
/// cell), then the rows, which scroll, down to one row; only then is the
/// legend hidden.
pub struct TreeCard {
    title: WidgetPod<dyn Widget>,
    list: WidgetPod<dyn Widget>,
    legend: WidgetPod<dyn Widget>,
    drawing: WidgetPod<dyn Widget>,
    footer: WidgetPod<dyn Widget>,
    /// The shape as last laid out.
    wide: bool,
    /// The legend's height when last shown.
    legend_h: f64,
    /// The legend is hidden for want of room.
    legend_hidden: bool,
}

/// The heights of a column of the tree's dialog: the rows, whether the
/// legend is shown, and the drawing below them (zero beside them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnFit {
    /// The rows' height.
    pub list: f64,
    /// The legend is shown.
    pub legend: bool,
    /// The drawing's height, in the stacked shape.
    pub drawing: f64,
}

/// How the title (`title` high), the rows (`list` high when all are
/// shown, `row` for one), the legend (`legend` high) and, when stacked,
/// the drawing (at least `floor` high, else none) share `room` pixels
/// above the footer, with `gap` between the rows and the legend. The
/// drawing gives way first, down to `floor`; then the rows, down to one
/// row; then the legend is hidden; last, the drawing goes below `floor`.
pub fn column_fit(
    room: f64,
    title: f64,
    list: f64,
    row: f64,
    legend: f64,
    gap: f64,
    floor: Option<f64>,
) -> ColumnFit {
    let one = row.min(list);
    let need = floor.unwrap_or(0.0);
    let stacked = floor.is_some();
    let drawing = |used: f64| if stacked { (room - used).max(0.0) } else { 0.0 };
    // With the legend: the rows as tall as there is room, all at most.
    let rest = room - title - gap - legend - need;
    if rest >= one {
        let list = rest.min(list);
        return ColumnFit {
            list,
            legend: true,
            drawing: drawing(title + list + gap + legend),
        };
    }
    // Without the legend.
    let rest = room - title - need;
    let list = rest.clamp(one, list.max(one));
    ColumnFit {
        list,
        legend: false,
        drawing: drawing(title + list),
    }
}

impl TreeCard {
    /// The arrangement of the five parts.
    pub fn new(
        title: NewWidget<impl Widget + ?Sized>,
        list: NewWidget<impl Widget + ?Sized>,
        legend: NewWidget<impl Widget + ?Sized>,
        drawing: NewWidget<impl Widget + ?Sized>,
        footer: NewWidget<impl Widget + ?Sized>,
    ) -> Self {
        TreeCard {
            title: title.erased().to_pod(),
            list: list.erased().to_pod(),
            legend: legend.erased().to_pod(),
            drawing: drawing.erased().to_pod(),
            footer: footer.erased().to_pod(),
            wide: false,
            legend_h: 0.0,
            legend_hidden: false,
        }
    }

    /// True when the legend is hidden for want of room, as last laid out.
    pub fn legend_hidden(&self) -> bool {
        self.legend_hidden
    }

    /// True when the rows sit beside the drawing, as last laid out.
    pub fn is_side_by_side(&self) -> bool {
        self.wide
    }

    fn height_at(ctx: &mut LayoutCtx<'_>, child: &mut WidgetPod<dyn Widget>, width: f64) -> f64 {
        ctx.compute_length(
            child,
            LenReq::MaxContent.into(),
            LayoutSize::maybe(Axis::Horizontal, Some(Length::px(width))),
            Axis::Vertical,
            Some(Length::px(width)),
        )
        .get()
    }

    /// Lays `child` out `width` wide at its own height, at (`x`, `y`);
    /// its height.
    fn put(
        ctx: &mut LayoutCtx<'_>,
        child: &mut WidgetPod<dyn Widget>,
        x: f64,
        y: f64,
        width: f64,
    ) -> f64 {
        let h = Self::height_at(ctx, child, width);
        ctx.run_layout(child, Size::new(width, h));
        ctx.place_child(child, Point::new(x, y));
        h
    }

    /// The width of 40 wide characters in the rows' type.
    fn forty_chars(ctx: &mut LayoutCtx<'_>) -> f64 {
        let text = "M".repeat(40);
        let (fcx, lcx) = ctx.text_contexts();
        let mut b = lcx.ranged_builder(fcx, &text, 1.0, true);
        b.push_default(StyleProperty::FontFamily(FontFamily::Source(
            crate::fonts::DEFAULT_STACK.into(),
        )));
        b.push_default(StyleProperty::FontSize(theme::ui_size(
            theme::UI_TEXT + 1.0,
        )));
        b.push_default(StyleProperty::Brush(BrushIndex(0)));
        let mut l: Layout<BrushIndex> = b.build(&text);
        l.break_all_lines(None);
        f64::from(l.width())
    }
}

/// A key that reached the tree's dialog unhandled (from a button, Close
/// or the legend), as the rows and the drawing take it: Page Up, Page
/// Down and End size the drawing, and a command or function chord goes to
/// the driver. `None` for every other key.
pub fn card_key(k: &KeyboardEvent, platform: Platform) -> Option<CodeTreeAction> {
    if k.state != KeyState::Down || k.is_composing {
        return None;
    }
    let command = crate::keys::is_command(k.modifiers, platform);
    let function = matches!(&k.key, Key::Named(n) if crate::keys::is_function_key(n));
    if command || function {
        return crate::keys::chord(k, platform).map(CodeTreeAction::Chord);
    }
    if k.modifiers.ctrl() || k.modifiers.alt() || k.modifiers.meta() || k.modifiers.shift() {
        return None;
    }
    match &k.key {
        Key::Named(NamedKey::PageUp) => Some(CodeTreeAction::Size(CwTreeSize::Larger)),
        Key::Named(NamedKey::PageDown) => Some(CodeTreeAction::Size(CwTreeSize::Smaller)),
        Key::Named(NamedKey::End) => Some(CodeTreeAction::Size(CwTreeSize::Switch)),
        _ => None,
    }
}

impl Widget for TreeCard {
    type Action = CodeTreeAction;

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        // Keys the rows and the drawing handle never reach here; from
        // the buttons they work as there, so the keys the buttons show
        // work while a button has the focus.
        let TextEvent::Keyboard(k) = event else {
            return;
        };
        if let Some(action) = card_key(k, Platform::current()) {
            ctx.submit_action::<CodeTreeAction>(action);
            ctx.set_handled();
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.title);
        ctx.register_child(&mut self.list);
        ctx.register_child(&mut self.legend);
        ctx.register_child(&mut self.drawing);
        ctx.register_child(&mut self.footer);
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        _axis: Axis,
        len_req: LenReq,
        _cross: Option<Length>,
    ) -> Length {
        // The dialog fills the window and gives the card its size.
        match len_req {
            LenReq::FitContent(space) => space,
            _ => Length::px(dialog::WIDTH_TEXT * f64::from(theme::text_scale())),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let scale = f64::from(theme::text_scale());
        let gap = dialog::FOOTER_GAP;
        let (w, h) = (size.width.max(0.0), size.height.max(0.0));
        self.wide = side_by_side(w, scale);
        // The footer, at the bottom, the full width.
        let fh = Self::height_at(ctx, &mut self.footer, w);
        ctx.run_layout(&mut self.footer, Size::new(w, fh));
        ctx.place_child(&mut self.footer, Point::new(0.0, (h - fh).max(0.0)));
        let above = (h - fh - gap).max(0.0);
        let col = if self.wide {
            rows_column(w, Self::forty_chars(ctx), scale)
        } else {
            w
        };
        // The heights first, then the room each part gets.
        let title_h = Self::put(ctx, &mut self.title, 0.0, 0.0, col);
        let list_h = Self::height_at(ctx, &mut self.list, col);
        if !self.legend_hidden {
            self.legend_h = Self::height_at(ctx, &mut self.legend, col);
        }
        let floor = (!self.wide).then_some(FLOOR_CELL * scale);
        let fit = column_fit(
            above,
            title_h,
            list_h,
            dialog::LIST_ROW_H,
            self.legend_h,
            gap,
            floor,
        );
        ctx.run_layout(&mut self.list, Size::new(col, fit.list));
        ctx.place_child(&mut self.list, Point::new(0.0, title_h));
        let mut y = title_h + fit.list;
        if fit.legend == self.legend_hidden {
            self.legend_hidden = !fit.legend;
            ctx.set_stashed(&mut self.legend, self.legend_hidden);
            if fit.legend {
                // Shown again: its height at this width, measured now. A
                // stale height is only off by its wrapping, for one frame,
                // and the next layout measures it again.
                self.legend_h = Self::height_at(ctx, &mut self.legend, col);
            }
        }
        if fit.legend {
            y += gap;
            ctx.run_layout(&mut self.legend, Size::new(col, self.legend_h));
            ctx.place_child(&mut self.legend, Point::new(0.0, y));
            y += self.legend_h;
        }
        if self.wide {
            let x = col + gap * 2.0;
            ctx.run_layout(&mut self.drawing, Size::new((w - x).max(0.0), above));
            ctx.place_child(&mut self.drawing, Point::new(x, 0.0));
        } else {
            ctx.run_layout(&mut self.drawing, Size::new(w, fit.drawing));
            ctx.place_child(&mut self.drawing, Point::new(0.0, y));
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[
            self.title.id(),
            self.list.id(),
            self.legend.id(),
            self.drawing.id(),
            self.footer.id(),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(p: &str) -> Code {
        Code::parse(p).unwrap()
    }

    #[test]
    fn a_dit_child_is_above_a_dah_child_and_a_parent_between() {
        let t = textweaver_app::CodeTree::new();
        let at = place(&t);
        for (i, n) in t.nodes().iter().enumerate() {
            assert_eq!(at[i].0, n.code.elements(), "one column per element");
            if let (Some(d), Some(h)) = (n.dit, n.dah) {
                assert!(at[d].1 < at[h].1, "{}: dit above dah", n.code);
                assert!((at[i].1 - (at[d].1 + at[h].1) / 2.0).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn no_two_nodes_meet() {
        let t = textweaver_app::CodeTree::new();
        let at = place(&t);
        for i in 0..at.len() {
            for j in i + 1..at.len() {
                let same = at[i].0 == at[j].0 && (at[i].1 - at[j].1).abs() < 0.5;
                assert!(!same, "{} and {}", t.nodes()[i].code, t.nodes()[j].code);
            }
        }
    }

    #[test]
    fn the_place_column_scrolls_into_view_sideways() {
        // Ten columns at the smallest cell need 240 pixels; at the largest
        // text scale, more than any window. A drawing 100 pixels wide
        // keeps the place's column in view.
        let item = |col: usize| Item {
            code: Code::EMPTY,
            mark: String::new(),
            name: String::new(),
            description: String::new(),
            level: col,
            parent: None,
            has_children: false,
            position: 0,
            siblings: 1,
            at: (col, 0.0),
        };
        let snap = Snapshot {
            nodes: (0..10).map(item).collect(),
            place: Some(9),
            last: None,
            rows: 1.0,
            cols: 10,
            view: CwTreeViewMode::Follow,
            zoom: 100,
            direction: CwTreeDirection::Across,
        };
        let mut t = CodeTree::new(snap, "tree", Palette::galaxy());
        t.cell = MIN_CELL;
        t.col_w = MIN_CELL;
        let size = Size::new(100.0, 100.0);
        t.scroll_to_place(size);
        let x = t.center(9).x;
        assert!(x > 0.0 && x < size.width, "deepest column at {x}");
        // Back to the start: the first column in view again.
        t.snap.place = Some(0);
        t.scroll_to_place(size);
        let x = t.center(0).x;
        assert!(x > 0.0 && x < size.width, "first column at {x}");
    }

    #[test]
    fn the_cells_follow_the_text_scale() {
        // As fonts.rs tests the default size: the pure function at each
        // scale, since the scale itself is one global for the process.
        assert_eq!(cells_at(1.0), (MIN_CELL, MAX_CELL));
        assert_eq!(cells_at(2.0), (MIN_CELL * 2.0, MAX_CELL * 2.0));
        let (small, large) = cells_at(2.25);
        assert!(small > MIN_CELL && large > MAX_CELL);
    }

    #[test]
    fn the_keys_of_the_drawing() {
        let k = |s: &str| Key::Character(s.into());
        assert_eq!(
            key_move(&Key::Named(NamedKey::ArrowUp)),
            Some(CodeTreeAction::Move(CwTreeMove::Dit))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::ArrowDown)),
            Some(CodeTreeAction::Move(CwTreeMove::Dah))
        );
        assert_eq!(
            key_move(&k("[")),
            Some(CodeTreeAction::Move(CwTreeMove::Dit))
        );
        assert_eq!(
            key_move(&k("]")),
            Some(CodeTreeAction::Move(CwTreeMove::Dah))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::Backspace)),
            Some(CodeTreeAction::Move(CwTreeMove::Back))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::ArrowLeft)),
            Some(CodeTreeAction::Move(CwTreeMove::Back))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::Home)),
            Some(CodeTreeAction::Move(CwTreeMove::Start))
        );
        assert_eq!(
            key_move(&k(" ")),
            Some(CodeTreeAction::Move(CwTreeMove::Again))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::Enter)),
            Some(CodeTreeAction::Move(CwTreeMove::Again))
        );
        assert_eq!(
            key_move(&k("k")),
            Some(CodeTreeAction::Move(CwTreeMove::Find('k')))
        );
        assert_eq!(
            key_move(&Key::Named(NamedKey::Escape)),
            Some(CodeTreeAction::Close)
        );
        assert_eq!(key_move(&Key::Named(NamedKey::ArrowRight)), None);
        assert_eq!(key_move(&Key::Named(NamedKey::Tab)), None);
        let _ = code("-.-");
    }

    // ---- The sizes and directions (beta 7, wave 4, lane T) ----

    /// The International Telecommunication Union's characters: letters,
    /// figures and the common signs, without prosigns or accented letters.
    const STANDARD: &str = "abcdefghijklmnopqrstuvwxyz0123456789.,:?'-/()\"=+@";

    fn extent_of(t: &textweaver_app::CodeTree) -> Extent {
        let at = place(t);
        Extent {
            leaves: at.iter().map(|(_, r)| *r).fold(0.0, f64::max) + 1.0,
            levels: t.depth() + 1,
        }
    }

    fn standard() -> textweaver_app::CodeTree {
        textweaver_app::CodeTree::of(&STANDARD.chars().collect::<Vec<_>>())
    }

    fn extended() -> textweaver_app::CodeTree {
        textweaver_app::CodeTree::new()
    }

    /// The tree's nodes as the drawing has them, with no words.
    fn items(t: &textweaver_app::CodeTree) -> Vec<Item> {
        let at = place(t);
        t.nodes()
            .iter()
            .enumerate()
            .map(|(i, n)| Item {
                code: n.code,
                mark: String::new(),
                name: String::new(),
                description: String::new(),
                level: n.code.elements(),
                parent: n.parent,
                has_children: n.has_children(),
                position: 0,
                siblings: 1,
                at: at[i],
            })
            .collect()
    }

    /// Every node's center, plus half a cell, is inside `room`.
    fn all_inside(t: &textweaver_app::CodeTree, room: Size, dir: Direction, cell: f64) -> bool {
        let e = extent_of(t);
        let (_, level_room) = axes(room, dir);
        let geo = Geometry {
            dir,
            cell,
            step: level_step(cell, level_room, e.levels),
        };
        let half = cell / 2.0;
        items(t).iter().all(|n| {
            let c = geo.center(n.at);
            c.x - half >= -1e-6
                && c.y - half >= -1e-6
                && c.x + half <= room.width + 1e-6
                && c.y + half <= room.height + 1e-6
        })
    }

    #[test]
    fn the_whole_tree_fits_or_is_at_the_floor() {
        for t in [standard(), extended()] {
            let e = extent_of(&t);
            for (w, h) in [(1600.0, 900.0), (1200.0, 700.0), (600.0, 400.0)] {
                let room = Size::new(w, h);
                for dir in [Direction::Across, Direction::Down] {
                    let (cell, fits) = whole_cell(room, e, dir, 1.0);
                    assert!((FLOOR_CELL..=WHOLE_MAX_CELL).contains(&cell), "{cell}");
                    if fits {
                        assert!(all_inside(&t, room, dir, cell), "{w}x{h} {dir:?} {cell}");
                    } else {
                        assert_eq!(cell, FLOOR_CELL, "{w}x{h} {dir:?}");
                        assert!(fitting_cell(room, e, dir) < FLOOR_CELL);
                    }
                }
            }
        }
    }

    #[test]
    fn the_whole_cell_is_held_from_24_to_96() {
        let e = Extent {
            leaves: 4.0,
            levels: 2,
        };
        let huge = Size::new(4000.0, 4000.0);
        assert_eq!(
            whole_cell(huge, e, Direction::Across, 1.0),
            (WHOLE_MAX_CELL, true)
        );
        assert_eq!(
            whole_cell(huge, e, Direction::Across, 2.0),
            (WHOLE_MAX_CELL * 2.0, true)
        );
        let tiny = Size::new(30.0, 30.0);
        assert_eq!(
            whole_cell(tiny, e, Direction::Across, 1.0),
            (FLOOR_CELL, false)
        );
        // Exactly at the floor still fits.
        let edge = Size::new(48.0, 96.0);
        assert_eq!(whole_cell(edge, e, Direction::Across, 1.0), (24.0, true));
    }

    #[test]
    fn automatic_picks_down_for_a_wide_room_and_says_which() {
        let e = extent_of(&extended());
        let wide = Size::new(1600.0, 900.0);
        let picked = pick_direction(CwTreeDirection::Auto, wide, e);
        eprintln!("automatic at 1600 by 900 picks {picked:?}");
        assert_eq!(picked, Direction::Down);
        // A tall room picks left to right; a chosen direction is kept.
        let tall = Size::new(900.0, 1600.0);
        assert_eq!(
            pick_direction(CwTreeDirection::Auto, tall, e),
            Direction::Across
        );
        assert_eq!(
            pick_direction(CwTreeDirection::Across, wide, e),
            Direction::Across
        );
        assert_eq!(
            pick_direction(CwTreeDirection::Down, tall, e),
            Direction::Down
        );
        // Automatic picks the larger cell.
        let cell = |d| fitting_cell(wide, e, d);
        assert!(cell(Direction::Down) > cell(Direction::Across));
    }

    #[test]
    fn down_puts_the_start_on_top_dit_left_of_dah() {
        let t = extended();
        let geo = Geometry {
            dir: Direction::Down,
            cell: 32.0,
            step: 48.0,
        };
        let n = items(&t);
        let start = geo.center(n[0].at);
        for (i, node) in t.nodes().iter().enumerate() {
            let c = geo.center(n[i].at);
            assert!(c.y >= start.y, "{}: below the start", node.code);
            if let (Some(d), Some(h)) = (node.dit, node.dah) {
                let (dc, hc) = (geo.center(n[d].at), geo.center(n[h].at));
                assert!(dc.x < hc.x, "{}: dit left of dah", node.code);
                assert!(dc.y > c.y && (dc.y - hc.y).abs() < 1e-9, "one level down");
            }
        }
        // Across: the start at the left, dit above dah.
        let geo = Geometry {
            dir: Direction::Across,
            ..geo
        };
        let e = &t.nodes()[0];
        let (dc, hc) = (
            geo.center(n[e.dit.unwrap()].at),
            geo.center(n[e.dah.unwrap()].at),
        );
        assert!(dc.y < hc.y && dc.x > geo.center(n[0].at).x);
    }

    #[test]
    fn both_directions_space_levels_by_one_rule() {
        assert_eq!(level_step(32.0, 100.0, 10), 32.0, "never under a cell");
        assert_eq!(level_step(32.0, 1000.0, 10), 96.0, "never over three");
        assert_eq!(level_step(32.0, 500.0, 10), 50.0);
        assert_eq!(level_step(32.0, 500.0, 0), 96.0);
    }

    #[test]
    fn zoom_is_a_percent_of_the_standard_cell() {
        assert_eq!(zoom_cell(100, 1.0), 32.0);
        assert_eq!(zoom_cell(75, 1.0), 24.0);
        assert_eq!(zoom_cell(300, 1.0), 96.0);
        assert_eq!(zoom_cell(150, 2.0), 96.0);
        assert_eq!(cell_percent(24.0, 1.0), 75);
        assert_eq!(cell_percent(96.0, 1.0), 300);
        assert_eq!(cell_percent(48.0, 1.5), 100);
        // Every step from 75 to 300 is a whole cell size, at least the floor.
        let mut z = 75;
        while z <= 300 {
            assert!(zoom_cell(z, 1.0) >= FLOOR_CELL);
            assert_eq!(cell_percent(zoom_cell(z, 1.0), 1.0), z);
            z += 25;
        }
    }

    /// Follow keeps the place and the two levels after it in view; with
    /// less room, one level; with less, the place alone, centered. Along
    /// the longest branch (all dits) in both directions.
    #[test]
    fn follow_keeps_the_place_and_the_next_levels_in_view() {
        let t = extended();
        let n = items(&t);
        let e = extent_of(&t);
        // The longest branch: dit after dit from the start.
        let mut branch = vec![0];
        while let Some(d) = t.nodes()[*branch.last().unwrap()].dit {
            branch.push(d);
        }
        assert!(branch.len() >= 6);
        for dir in [Direction::Across, Direction::Down] {
            let cell = 32.0;
            let geo = Geometry {
                dir,
                cell,
                step: cell,
            };
            let in_view = |off: Vec2, room: Size, i: usize| {
                let c = geo.center(n[i].at);
                let (x, y) = (c.x - off.x, c.y - off.y);
                x - cell / 2.0 >= -1e-6
                    && y - cell / 2.0 >= -1e-6
                    && x + cell / 2.0 <= room.width + 1e-6
                    && y + cell / 2.0 <= room.height + 1e-6
            };
            // Room for three levels along the levels, and wide along the
            // leaves: each place and the two dits after it are in view.
            let room = match dir {
                Direction::Across => Size::new(cell * 3.0, 4000.0),
                Direction::Down => Size::new(4000.0, cell * 3.0),
            };
            let mut off = Vec2::ZERO;
            for (k, &p) in branch.iter().enumerate() {
                off = follow_scroll(&n, p, geo, e, room, off);
                assert!(in_view(off, room, p), "{dir:?} place {k}");
                for &next in branch.iter().skip(k + 1).take(2) {
                    assert!(in_view(off, room, next), "{dir:?} after {k}");
                }
            }
            // Room for two levels: the place and one.
            let room2 = match dir {
                Direction::Across => Size::new(cell * 2.0, 4000.0),
                Direction::Down => Size::new(4000.0, cell * 2.0),
            };
            let mut off = Vec2::ZERO;
            for (k, &p) in branch.iter().enumerate() {
                off = follow_scroll(&n, p, geo, e, room2, off);
                assert!(in_view(off, room2, p), "{dir:?} place {k}");
                if let Some(&next) = branch.get(k + 1) {
                    assert!(in_view(off, room2, next), "{dir:?} one after {k}");
                }
            }
            // Less than a cell: the place centered.
            let tiny = Size::new(20.0, 20.0);
            let p = branch[3];
            let off = follow_scroll(&n, p, geo, e, tiny, Vec2::ZERO);
            let c = geo.center(n[p].at);
            assert!((c.x - off.x - 10.0).abs() < 1e-6 && (c.y - off.y - 10.0).abs() < 1e-6);
        }
    }

    #[test]
    fn the_rows_sit_beside_the_drawing_from_900() {
        assert!(side_by_side(900.0, 1.0));
        assert!(side_by_side(1400.0, 1.0));
        assert!(!side_by_side(899.0, 1.0));
        assert!(!side_by_side(1200.0, 1.5));
        // The rows' column: 40 characters and margins, at most half.
        assert_eq!(rows_column(1600.0, 400.0, 1.0), 432.0);
        assert_eq!(rows_column(900.0, 600.0, 1.0), 450.0);
    }

    /// The numbers the spec asks the builder to report: each set's leaves
    /// and levels, and the whole-tree cell at 1920 by 1080 both ways (the
    /// room is the drawing's, so the dialog's margins and rows come off
    /// first; the whole window is the upper bound).
    #[test]
    fn the_sets_sizes_at_1920_by_1080() {
        let room = Size::new(1920.0, 1080.0);
        for (name, t) in [("standard", standard()), ("extended", extended())] {
            let e = extent_of(&t);
            let across = whole_cell(room, e, Direction::Across, 1.0);
            let down = whole_cell(room, e, Direction::Down, 1.0);
            eprintln!(
                "{name}: {} nodes, {} leaves, {} levels; across {across:?}, down {down:?}",
                t.nodes().len(),
                e.leaves,
                e.levels
            );
            assert!(across.1 && down.1, "{name} fits 1920 by 1080");
        }
    }
}
