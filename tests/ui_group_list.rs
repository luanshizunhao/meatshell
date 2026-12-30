//! Quick Connect folders: a collapsed folder must close up completely (#654).
//!
//! Renders the production `Welcome` list, because the bug was invisible to the
//! row model: rows were flagged hidden and yet still took their height.
//!
//! Set `MEATSHELL_GROUPS_QA_DIR` to also write the frames as PNGs.
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Rgb8Pixel};
use std::rc::Rc;

slint::slint! {
    import "../ui/fonts/MaterialIcons-Regular.ttf";
    import { Theme } from "../ui/theme.slint";
    import { Welcome, SessionInfo } from "../ui/welcome.slint";
    export { SessionInfo }

    export component GroupsFixture inherits Window {
        width: 300px; height: 560px;
        in property <[SessionInfo]> sessions;
        pure callback encode(string) -> data-transfer;
        pure callback decode(data-transfer) -> string;
        out property <string> moved;
        out property <int> connects;
        out property <int> created;
        background: Theme.window-base;
        Welcome {
            width: 100%; height: 100%;
            compact: true;
            sessions: root.sessions;
            session-drag-data(id) => { return root.encode(id); }
            session-drag-id(data) => { return root.decode(data); }
            move-session(id, folder) => { root.moved = id + ":" + folder; }
            place-session(id, other, after) => { root.moved = id + (after ? ">" : "<") + other; }
            connect-session(id) => { root.connects += 1; }
            new-group => { root.created += 1; }
        }
    }
}

struct Backend(Rc<MinimalSoftwareWindow>);
impl slint::platform::Platform for Backend {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

const W: u32 = 300;
const H: u32 = 560;

fn frame(window: &MinimalSoftwareWindow, name: &str) -> Vec<Rgb8Pixel> {
    let mut pixels = vec![Rgb8Pixel::default(); (W * H) as usize];
    // Twice: the first pass creates the rows, the second settles the layout.
    for _ in 0..2 {
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, W as usize);
        });
    }
    if let Ok(dir) = std::env::var("MEATSHELL_GROUPS_QA_DIR") {
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        std::fs::create_dir_all(&dir).unwrap();
        let path = std::path::Path::new(&dir).join(name);
        image::save_buffer(path, &bytes, W, H, image::ColorType::Rgb8).unwrap();
    }
    pixels
}

fn folder(path: &str, collapsed: bool, hidden: bool) -> SessionInfo {
    SessionInfo {
        group: path.into(),
        group_header: path.into(),
        label: path.rsplit('/').next().unwrap().into(),
        depth: path.matches('/').count() as i32,
        collapsed,
        hidden,
        group_can_up: true,
        group_can_down: true,
        ..Default::default()
    }
}

#[test]
fn a_collapsed_folder_leaves_no_gap_for_its_subfolders() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let ui = GroupsFixture::new().unwrap();
    ui.show().unwrap();
    window.set_size(slint::PhysicalSize::new(W, H));
    let show =
        |rows: Vec<SessionInfo>| ui.set_sessions(Rc::new(slint::VecModel::from(rows)).into());

    show(vec![folder("C", true, false), folder("D", true, false)]);
    let flat = frame(&window, "flat.png");

    // Eight subfolders under C, closed or open themselves, one holding a session.
    let mut rows = vec![folder("C", true, false)];
    for i in 0..8 {
        let mut row = folder(&format!("C/{i}"), i % 2 == 0, true);
        if i == 1 {
            row.id = "s".into();
            row.name = "web".into();
        }
        rows.push(row);
    }
    rows.push(folder("D", true, false));
    show(rows);
    let nested = frame(&window, "nested.png");
    assert!(
        flat.iter()
            .zip(&nested)
            .all(|(a, b)| (a.r, a.g, a.b) == (b.r, b.g, b.b)),
        "hidden subfolders must not push D down"
    );

    ui.hide().unwrap();
}

#[test]
fn sidebar_create_and_drop_use_real_pointer_gestures() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Backend(window.clone()))).unwrap();
    let ui = GroupsFixture::new().unwrap();
    ui.on_encode(|id| {
        let mut data = slint::DataTransfer::default();
        if !id.is_empty() {
            data.set_user_data(Rc::new(id));
        }
        data
    });
    ui.on_decode(|data| {
        data.user_data()
            .and_then(|v| v.downcast_ref::<slint::SharedString>().cloned())
            .unwrap_or_default()
    });
    ui.show().unwrap();
    window.set_size(slint::PhysicalSize::new(W, H));
    let mut host = folder("C", false, false);
    host.id = "s".into();
    host.name = "web".into();
    let mut other = folder("E", false, false);
    other.id = "t".into();
    other.name = "db".into();
    let mut built_in = folder("system", true, false);
    built_in.builtin = true;
    ui.set_sessions(
        Rc::new(slint::VecModel::from(vec![
            host,
            folder("C/D", true, false),
            other,
            built_in,
        ]))
        .into(),
    );
    frame(&window, "hosts.png");
    let left = PointerEventButton::Left;
    let right = PointerEventButton::Right;
    let click = |x, y, button| {
        let position = LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
    };
    let drag = |y, name| {
        let position = LogicalPosition::new(100., 199.);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: left,
        });
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(100., 212.),
        });
        let position = LogicalPosition::new(100., y);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        frame(&window, name);
        window.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: left,
        });
    };
    drag(432., "cancel.png");
    assert_eq!(ui.get_moved(), "");
    drag(346., "system.png");
    assert_eq!(ui.get_moved(), "", "built-in folders reject saved sessions");
    drag(239., "drop.png");
    assert_eq!(ui.get_moved(), "s:C/D");
    drag(318., "after.png");
    assert_eq!(ui.get_moved(), "s>t");
    assert_eq!(ui.get_connects(), 0);
    click(100., 199., left);
    assert_eq!(ui.get_connects(), 1);
    click(60., 395., right);
    frame(&window, "blank-menu.png");
    click(110., 412., left);
    assert_eq!(ui.get_created(), 1);
    click(220., 77., left);
    assert_eq!(
        ui.get_created(),
        2,
        "group creation is also available without a menu"
    );

    // A built-in header has no rename/delete actions, but can start a new group.
    click(60., 346., right);
    frame(&window, "system-menu.png");
    click(110., 364., left);
    assert_eq!(ui.get_created(), 3);

    click(120., 150., right);
    frame(&window, "menu.png");
    click(180., 385., left);
    assert_eq!(ui.get_created(), 4);
    assert_eq!(ui.get_connects(), 1);

    click(60., 199., right);
    frame(&window, "session-menu.png");
    assert_eq!(ui.get_connects(), 1, "a right-click must not connect");
    click(34., 490., left);

    ui.set_sessions(Default::default());
    frame(&window, "empty.png");
    click(60., 395., right);
    frame(&window, "empty-menu.png");
    click(110., 412., left);
    assert_eq!(
        ui.get_created(),
        5,
        "the first group needs no existing hosts"
    );
}
