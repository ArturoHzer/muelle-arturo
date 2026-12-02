//! Real compositor contracts; offscreen owned windows, no focus or input changes.
use super::*;
use windows::{
    System::DispatcherQueueController,
    Win32::{
        System::WinRT::{
            CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, IsWindowVisible},
    },
};

fn queue() -> Result<DispatcherQueueController> {
    Ok(unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    })
}

fn place(scale: f32) -> Place {
    Place::Bar {
        left: -32000,
        right: -31500,
        top: -32000,
        bottom: -32000 + (28.0 * scale) as i32,
    }
}

fn screen_x(view: &Companion) -> Result<f32> {
    Ok(view.origin.0 as f32 + view.playback.fit_x(view.motion_x()?))
}

#[test]
#[ignore = "Owned offscreen compositor clock; no focus, pointer or system preference changes"]
fn native_compositor_progress_is_readable_without_restarting_the_walk() -> Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{PeekMessageW, DispatchMessageW, MSG, PM_REMOVE};
    let _queue = queue()?;
    let gfx = Gfx::new()?;
    let mut view = Companion::new(&gfx, Character::Santa, place(1.0), 1.0, Entrance::Quiet, None)?;
    view.set_motion(true)?;
    view.script = VecDeque::from([Act::Walk(Spot::Away)]);
    view.advance(&gfx)?;
    let clock = view.path.TryGetAnimationController(h!("Offset"))?;
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut message = MSG::default();
    while Instant::now() < deadline && clock.Progress()? <= 0.0 {
        unsafe { while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&message); } }
        std::thread::sleep(Duration::from_millis(16));
    }
    let before = clock.Progress()?;
    assert!(before > 0.0 && before < 1.0, "live controller progress: {before}");
    view.pause()?;
    let stopped = clock.Progress()?;
    std::thread::sleep(Duration::from_millis(40));
    assert!((clock.Progress()? - stopped).abs() < 0.001);
    view.resume()?;
    assert_eq!(view.path.TryGetAnimationController(h!("Offset"))?, clock);
    assert!(clock.Progress()? >= stopped);
    Ok(())
}

const CHARACTERS: [Character; 7] = [
    Character::Crab,
    Character::Cat,
    Character::Fox,
    Character::Capybara,
    Character::Mochi,
    Character::Girl,
    Character::Santa,
];

#[test]
#[ignore = "Offscreen owned compositor windows; no focus, pointer, settings or real Dock changes"]
fn native_alt_tab_retains_clocks_poses_workouts_and_windows_for_every_mascot() -> Result<()> {
    let _queue = queue()?;
    let gfx = Gfx::new()?;
    let foreground = unsafe { GetForegroundWindow() };
    for character in CHARACTERS {
        for scale in [1.0, 1.5, 2.0] {
            let mut view =
                Companion::new(&gfx, character, place(scale), scale, Entrance::Quiet, None)?;
            let hwnd = view.hwnd;
            let art = view.neutral.Brush()?;
            view.set_motion(true)?;
            for act in [
                Act::Walk(Spot::Away),
                Act::Hop(2),
                Act::Workout,
                Act::Rest(Duration::from_secs(3)),
            ] {
                view.script = VecDeque::from([act, Act::Smile]);
                view.advance(&gfx)?;
                let script = view.script.clone();
                let x = view.x;
                let still = view.still;
                let workout = view.workout.as_ref().map(|view| view.root.clone());
                view.pause()?;
                let clocks = view
                    .playback
                    .paused
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("paused clocks"))?
                    .clone();
                assert!(view.is_paused());
                assert!(!unsafe { IsWindowVisible(view.hwnd) }.as_bool());
                for clock in &clocks {
                    clock.SetProgress(0.37)?;
                }
                assert_eq!(view.react(&gfx, Poke::Click)?, None);
                view.pause()?;
                assert_eq!(view.playback.paused.as_ref(), Some(&clocks));
                assert_eq!(view.script, script);
                assert!(view.reflow_bar(place(scale))?);
                view.resume()?;
                assert!(!view.is_paused());
                assert!(unsafe { IsWindowVisible(view.hwnd) }.as_bool());
                for clock in clocks {
                    assert!(
                        (clock.Progress()? - 0.37).abs() < 0.04,
                        "the clock must not restart"
                    );
                }
                assert_eq!(view.hwnd, hwnd);
                assert_eq!(view.neutral.Brush()?, art);
                assert_eq!(
                    view.workout.as_ref().map(|view| &view.root),
                    workout.as_ref()
                );
                assert_eq!(view.script, script);
                assert_eq!(view.x, x);
                assert_eq!(view.still, still);
            }
        }
    }
    assert_eq!(unsafe { GetForegroundWindow() }, foreground);
    Ok(())
}

#[test]
#[ignore = "Offscreen owned compositor windows; only their geometry and clocks are changed"]
fn native_resumed_bar_motion_preserves_position_and_clamps_only_when_needed() -> Result<()> {
    let _queue = queue()?;
    let gfx = Gfx::new()?;
    for character in CHARACTERS {
        let scale = 1.5;
        let original = place(scale);
        let mut view = Companion::new(&gfx, character, original, scale, Entrance::Quiet, None)?;
        view.set_motion(true)?;
        view.script = VecDeque::from([Act::Walk(Spot::Away), Act::Workout]);
        view.advance(&gfx)?;
        let clock = view.path.TryGetAnimationController(h!("Offset"))?;
        view.pause()?;
        clock.SetProgress(0.5)?;
        let x = screen_x(&view)?;
        let moved = Place::Bar {
            left: -31960,
            right: -31500,
            top: -32000,
            bottom: -31958,
        };
        assert!(view.reflow_bar(moved)?);
        assert!((screen_x(&view)? - x).abs() < 0.01);
        let fit = view
            .playback
            .fit
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("bar fit"))?;
        let width = (view.size.0 + fit.insets.0 + fit.insets.1 + 20.0).ceil() as i32;
        let narrow = Place::Bar {
            left: -31990,
            right: -31990 + width,
            top: -32000,
            bottom: -31958,
        };
        assert!(view.reflow_bar(narrow)?);
        let clamped = screen_x(&view)?;
        let fit = view
            .playback
            .fit
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("bar fit"))?;
        assert!((clamped - (-31990.0 + width as f32 - view.size.0 - fit.insets.1)).abs() < 0.01);
        assert!(view.reflow_bar(original)?);
        assert!(
            (screen_x(&view)? - clamped).abs() < 0.01,
            "growing the gap must not teleport back"
        );
        assert!(!view.reflow_bar(Place::Bar {
            left: -32000,
            right: -31999,
            top: -32000,
            bottom: -31958
        })?);
        assert!(view.is_paused());
        assert_eq!(clock, view.path.TryGetAnimationController(h!("Offset"))?);
        assert_eq!(clock.Progress()?, 0.5);
        view.resume()?;
        assert_eq!(view.script, VecDeque::from([Act::Workout]));
    }
    Ok(())
}
