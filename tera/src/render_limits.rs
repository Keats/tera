/// Optional limits applied while rendering a template.
///
/// Limits are set on the [`Tera`](crate::Tera) instance with
/// [`set_render_limits`](crate::Tera::set_render_limits) and are off by default:
/// with no limit set, rendering behaves exactly as before.
///
/// The instruction budget is shared by everything a single top-level render
/// call executes, including `{% include %}`, components and blocks. Time spent
/// inside a single filter, test or function call counts as one instruction, so
/// this bounds template control flow, not work done by custom Rust code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RenderLimits {
    /// Maximum number of instructions a single render may execute.
    /// `None` means no limit. Rendering stops with
    /// [`InstructionLimitExceeded`](crate::ErrorKind::InstructionLimitExceeded)
    /// once the budget is exhausted.
    pub max_instructions: Option<u64>,
}
