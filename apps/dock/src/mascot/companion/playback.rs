//! Retain compositor clocks and fit the existing motion into a changed bar gap.
use super::*;
use windows::{
    UI::Composition::{AnimationController, Visual},
    Win32::Foundation::{E_NOINTERFACE, E_POINTER},
};

pub(super) struct Walk {
    pub from: f32,
    pub to: f32,
    pub controller: AnimationController,
}

struct Fit {
    shift: f32,
    left: f32,
    right: f32,
    insets: (f32, f32),
}

pub(super) struct Playback {
    root: ContainerVisual,
    pub walk: Option<Walk>,
    paused: Option<Vec<AnimationController>>,
    fit: Option<Fit>,
}

impl Playback {
    pub fn new(
        root: ContainerVisual,
        path: &ContainerVisual,
        width: f32,
        body: f32,
        insets: (f32, f32),
        bar: bool,
    ) -> Result<Self> {
        let fit = bar.then_some(Fit {
            shift: 0.0,
            left: insets.0,
            right: width - body - insets.1,
            insets,
        });
        if let Some(fit) = &fit {
            let bounds = root.Properties()?;
            bounds.InsertScalar(h!("Shift"), fit.shift)?;
            bounds.InsertScalar(h!("Left"), fit.left)?;
            bounds.InsertScalar(h!("Right"), fit.right)?;
            let expression = root.Compositor()?.CreateExpressionAnimationWithExpression(h!(
                "Vector3(Clamp(mover.Offset.X + bounds.Shift, bounds.Left, bounds.Right) - mover.Offset.X, 0, 0)"
            ))?;
            expression.SetReferenceParameter(h!("mover"), path)?;
            expression.SetReferenceParameter(h!("bounds"), &bounds)?;
            root.StartAnimation(h!("Offset"), &expression)?;
        }
        Ok(Self {
            root,
            walk: None,
            paused: None,
            fit,
        })
    }

    pub fn fit_x(&self, x: f32) -> f32 {
        self.fit
            .as_ref()
            .map_or(x, |fit| (x + fit.shift).clamp(fit.left, fit.right))
    }
}

fn controllers(visual: &Visual, out: &mut Vec<AnimationController>) -> Result<()> {
    for property in [
        h!("Offset"),
        h!("Opacity"),
        h!("Scale"),
        h!("RotationAngleInDegrees"),
    ] {
        match visual.TryGetAnimationController(property) {
            Ok(controller) => out.push(controller),
            // WinRT returns null for a missing keyframe animation or an expression.
            Err(error) if error.code().is_ok() || error.code() == E_POINTER => {}
            Err(error) => return Err(error.into()),
        }
    }
    match visual.cast::<ContainerVisual>() {
        Ok(container) => {
            let children = container.Children()?.First()?;
            while children.HasCurrent()? {
                controllers(&children.Current()?, out)?;
                children.MoveNext()?;
            }
        }
        Err(error) if error.code() == E_NOINTERFACE => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

impl Companion {
    pub fn is_paused(&self) -> bool {
        self.playback.paused.is_some()
    }

    /// Idempotent; no animations are stopped or regenerated, including workouts.
    pub fn pause(&mut self) -> Result<()> {
        if self.is_paused() {
            return Ok(());
        }
        let mut paused = Vec::new();
        controllers(&self.playback.root.cast()?, &mut paused)?;
        for controller in &paused {
            controller.Pause()?;
        }
        self.playback.paused = Some(paused);
        // Hide the hit window without forgetting whether the current act is still.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            if let Some(hit) = self.hit {
                let _ = ShowWindow(hit, SW_HIDE);
                let _ = TRACKING.compare_exchange(
                    hit.0 as isize,
                    0,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
            }
        }
        Ok(())
    }

    pub fn resume(&mut self) -> Result<()> {
        let Some(paused) = self.playback.paused.take() else {
            return Ok(());
        };
        for controller in paused {
            controller.Resume()?;
        }
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        self.place_hit(self.still);
        Ok(())
    }

    fn motion_x(&self) -> Result<f32> {
        self.playback.walk.as_ref().map_or(Ok(self.x), |walk| {
            let t = walk.controller.Progress()?.clamp(0.0, 1.0);
            Ok(walk.from + (walk.to - walk.from) * t)
        })
    }

    /// Rebase the same keyframes: preserve screen position unless the new gap
    /// excludes it. A larger gap must not undo an earlier necessary adjustment.
    /// With insufficient room, leave this view paused until a later layout fits.
    pub fn reflow_bar(&mut self, place: Place) -> Result<bool> {
        if self.place == place {
            return Ok(true);
        }
        let Place::Bar {
            left,
            right,
            top,
            bottom,
        } = place
        else {
            return Ok(false);
        };
        let Some(fit) = self.playback.fit.as_ref() else {
            return Ok(false);
        };
        let width = (right - left) as f32;
        let minimum = fit.insets.0;
        let maximum = width - self.size.0 - fit.insets.1;
        if maximum < minimum {
            return Ok(false);
        }
        let x = self.motion_x()?;
        let screen_x = self.origin.0 as f32 + self.playback.fit_x(x);
        let desired = screen_x.clamp(left as f32 + minimum, left as f32 + maximum);
        let shift = desired - left as f32 - x;
        let bounds = self.playback.root.Properties()?;
        bounds.InsertScalar(h!("Shift"), shift)?;
        bounds.InsertScalar(h!("Left"), minimum)?;
        bounds.InsertScalar(h!("Right"), maximum)?;
        // The compositor clamps the whole original trajectory; not a frame loop.
        unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                left,
                top,
                right - left,
                bottom - top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )?;
        }
        if let Some(fit) = self.playback.fit.as_mut() {
            fit.shift = shift;
            fit.left = minimum;
            fit.right = maximum;
        }
        self.origin = (left, top);
        self.home = minimum - shift;
        self.away = maximum - shift;
        self.x = self.x.clamp(self.home, self.away);
        self.place = place;
        if !self.is_paused() {
            self.place_hit(self.still);
        }
        Ok(true)
    }
}

#[cfg(test)]
#[path = "playback/tests.rs"]
mod tests;
