//! Works around an error of Bevy 0.19 that wrote into foreign graphics memory on Macs.
//!
//! When a lamp with a shadow goes out (the engine's at thrust 0), Bevy still draws its shadow view
//! but no longer renews the list of work for it. The graphics card then repeats the work of an
//! earlier frame with numbers that now mean something else, and writes past the end of a buffer.
//! Vulkan keeps such writes inside the buffer, Metal does not. Measured here: with the lamp out,
//! every frame held such stale work, with this plugin none did. That it also made marks of the
//! interface grow into long rays, and once asked for 12 GB and ended the game, fits but was never
//! reproduced on purpose.
//!
//! [`StaleJobsPlugin`] empties the lists and the bindings made from them at the end of every frame;
//! Bevy fills them again for every view it prepares. Bevy does the same from pull request 26095 on
//! (issue 25595), which is in no release yet: remove this file with the first version that has it.

use bevy::{
    pbr::BinUnpackingBindGroups,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, batching::gpu_preprocessing::BinUnpackingBuffers},
};

/// Forgets the work lists of the graphics card after every frame.
pub struct StaleJobsPlugin;

impl Plugin for StaleJobsPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, forget.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Empties the lists of all views, also of those that were not prepared in this frame.
fn forget(
    buffers: Option<ResMut<BinUnpackingBuffers>>,
    groups: Option<ResMut<BinUnpackingBindGroups>>,
) {
    if let Some(mut buffers) = buffers {
        for view in buffers.view_phase_buffers.values_mut() {
            view.indexed_unpacking_jobs.clear();
            view.non_indexed_unpacking_jobs.clear();
        }
    }
    if let Some(mut groups) = groups {
        groups.clear();
    }
}

#[cfg(test)]
mod tests {
    /// Reminds of this file when Bevy is updated: with pull request 26095 in it, delete the file;
    /// without it, check that `forget` still empties everything and change the version here.
    /// What the plugin does needs a graphics card, so no test covers it.
    #[test]
    fn bevy_still_has_the_error() {
        let lock = include_str!("../../../Cargo.lock").replace('\r', "");
        assert!(lock.contains("name = \"bevy_render\"\nversion = \"0.19.1\""));
    }
}
