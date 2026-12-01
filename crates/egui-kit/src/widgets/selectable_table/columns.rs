//! Column specification and width computation. Fixed widths are used
//! verbatim; Flexible columns split the surplus evenly.

#[derive(Debug, Clone)]
pub struct ColumnSpec {
    pub label: String,
    pub kind: ColumnKind,
}

#[derive(Debug, Clone, Copy)]
pub enum ColumnKind {
    /// Takes the remaining horizontal space, but no less than
    /// `min_width`.
    Flexible { min_width: f32 },
    /// Fixed width in pixels.
    Fixed(f32),
}

pub(super) fn compute_column_widths(columns: &[ColumnSpec], available: f32) -> Vec<f32> {
    let fixed_total: f32 = columns
        .iter()
        .filter_map(|c| match c.kind {
            ColumnKind::Fixed(w) => Some(w),
            ColumnKind::Flexible { .. } => None,
        })
        .sum();
    let flexible_min: f32 = columns
        .iter()
        .filter_map(|c| match c.kind {
            ColumnKind::Flexible { min_width } => Some(min_width),
            ColumnKind::Fixed(_) => None,
        })
        .sum();
    let flexible_count = columns
        .iter()
        .filter(|c| matches!(c.kind, ColumnKind::Flexible { .. }))
        .count();
    let flexible_extra = (available - fixed_total - flexible_min).max(0.0);
    let flexible_each = flexible_extra / flexible_count.max(1) as f32;

    columns
        .iter()
        .map(|c| match c.kind {
            ColumnKind::Fixed(w) => w,
            ColumnKind::Flexible { min_width } => min_width + flexible_each,
        })
        .collect()
}
