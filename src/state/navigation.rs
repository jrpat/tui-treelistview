use std::hash::Hash;

use crate::projection::ProjectedNode;
use crate::style::TreeScrollPolicy;

use super::TreeListViewState;

impl<Id: Copy + Eq + Hash> TreeListViewState<Id> {
    /// Возвращает идентификатор выбранной строки.
    #[must_use]
    pub const fn selected_id(&self) -> Option<Id> {
        self.selected
    }

    /// Возвращает индекс выбранного вхождения в текущей проекции.
    #[must_use]
    pub const fn selected_index(&self) -> Option<usize> {
        self.selected_row
    }

    /// Выбирает первое видимое вхождение узла по идентификатору.
    pub fn select_id(&mut self, selected: Option<Id>) -> bool {
        let index = selected.and_then(|id| self.projection.index_of(id));
        self.set_selection(index)
    }

    /// Selects a row in the current projection.
    pub fn select_index(&mut self, index: Option<usize>) -> bool {
        self.set_selection(index)
    }

    /// Selects the first row.
    pub fn select_first(&mut self) -> bool {
        let first = self
            .projection
            .rows()
            .iter()
            .position(|row| row.node().is_some());
        self.select_index(first)
    }

    /// Selects the last row.
    pub fn select_last(&mut self) -> bool {
        let last = self
            .projection
            .rows()
            .iter()
            .rposition(|row| row.node().is_some());
        self.select_index(last)
    }

    /// Selects the previous row, starting at the last row when nothing is selected.
    pub fn select_prev(&mut self) -> bool {
        self.select_relative(-1)
    }

    /// Selects the next row, starting at the first row when nothing is selected.
    pub fn select_next(&mut self) -> bool {
        self.select_relative(1)
    }

    /// Moves selection by a signed number of physical display rows, skipping non-node rows.
    ///
    /// The physical target is clamped to the projection. When it is not selectable, search
    /// continues in the direction of movement and then falls back in the opposite direction.
    pub fn select_relative(&mut self, delta: isize) -> bool {
        if self.projection.is_empty() {
            return self.set_selection(None);
        }
        let Some(current) = self.selected_index() else {
            return if delta.is_negative() {
                self.select_last()
            } else {
                self.select_first()
            };
        };
        let target = current
            .min(self.projection.len() - 1)
            .saturating_add_signed(delta)
            .min(self.projection.len() - 1);
        let rows = self.projection.rows();
        let target = if rows[target].node().is_some() {
            Some(target)
        } else if delta.is_negative() {
            rows[..target]
                .iter()
                .rposition(|row| row.node().is_some())
                .or_else(|| {
                    rows[target.saturating_add(1)..]
                        .iter()
                        .position(|row| row.node().is_some())
                        .map(|offset| target.saturating_add(1).saturating_add(offset))
                })
        } else {
            rows[target.saturating_add(1)..]
                .iter()
                .position(|row| row.node().is_some())
                .map(|offset| target.saturating_add(1).saturating_add(offset))
                .or_else(|| rows[..target].iter().rposition(|row| row.node().is_some()))
        };
        target.is_some() && self.set_selection(target)
    }

    /// Selects the visible parent.
    pub fn select_parent(&mut self) -> bool {
        let parent = self.selected_node().and_then(ProjectedNode::parent_index);
        parent.is_some() && self.set_selection(parent)
    }

    /// Selects the first visible direct child.
    pub fn select_first_child(&mut self) -> bool {
        let Some(index) = self.selected_index() else {
            return false;
        };
        let Some(parent) = self.projection.rows().get(index).and_then(|row| row.node()) else {
            return false;
        };
        let child = self
            .projection
            .rows()
            .get(index.saturating_add(1))
            .filter(|candidate| {
                candidate.node().is_some() && candidate.level() == parent.level().saturating_add(1)
            })
            .map(|_| index.saturating_add(1));
        child.is_some() && self.set_selection(child)
    }

    /// Returns the selected node's parent even when a synthetic parent is hidden.
    #[must_use]
    pub fn selected_parent_id(&self) -> Option<Id> {
        self.selected_node().and_then(ProjectedNode::parent)
    }

    #[must_use]
    pub fn selected_level(&self) -> Option<usize> {
        self.selected_node().map(ProjectedNode::level)
    }

    #[must_use]
    pub const fn visible_len(&self) -> usize {
        self.projection.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.projection.is_empty()
    }

    pub fn visible_ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.projection
            .rows()
            .iter()
            .filter_map(|row| row.node_id())
    }

    #[must_use]
    pub fn visible_index_of(&self, id: Id) -> Option<usize> {
        self.projection.index_of(id)
    }

    #[must_use]
    pub fn visible_contains(&self, id: Id) -> bool {
        self.projection.index_of(id).is_some()
    }

    /// Returns the index of the first viewport row.
    #[must_use]
    pub const fn offset(&self) -> usize {
        self.offset
    }

    /// Sets the first viewport row independently of selection.
    pub fn set_offset(&mut self, offset: usize) -> bool {
        let offset = offset.min(self.projection.len().saturating_sub(1));
        let changed = self.offset != offset;
        self.offset = offset;
        self.selection_needs_visibility = false;
        changed
    }

    /// Scrolls the viewport without changing selection.
    pub fn scroll_view_by(&mut self, amount: isize) -> bool {
        let offset = if amount.is_negative() {
            self.offset.saturating_sub(amount.unsigned_abs())
        } else {
            self.offset.saturating_add(amount.cast_unsigned())
        };
        self.set_offset(offset)
    }

    #[must_use]
    pub const fn horizontal_offset(&self) -> u16 {
        self.horizontal_offset
    }

    pub const fn set_horizontal_offset(&mut self, offset: u16) -> bool {
        let changed = self.horizontal_offset != offset;
        self.horizontal_offset = offset;
        self.column_needs_visibility = false;
        changed
    }

    pub const fn scroll_horizontal_by(&mut self, amount: i16) -> bool {
        let offset = if amount.is_negative() {
            self.horizontal_offset.saturating_sub(amount.unsigned_abs())
        } else {
            self.horizontal_offset
                .saturating_add(amount.cast_unsigned())
        };
        self.set_horizontal_offset(offset)
    }

    pub(crate) fn clamp_horizontal_offset(&mut self, maximum: u16) {
        self.horizontal_offset = self.horizontal_offset.min(maximum);
    }

    #[must_use]
    pub const fn selected_column(&self) -> Option<usize> {
        self.selected_column
    }

    pub fn select_column(&mut self, column: Option<usize>, column_count: usize) -> bool {
        let column = column.filter(|column| *column < column_count);
        let changed = self.selected_column != column;
        self.selected_column = column;
        if changed {
            self.column_needs_visibility = column.is_some();
        }
        changed
    }

    pub fn select_column_left(&mut self, column_count: usize) -> bool {
        if column_count == 0 {
            return self.select_column(None, 0);
        }
        let column = self
            .selected_column
            .filter(|column| *column < column_count)
            .map_or(column_count - 1, |column| column.saturating_sub(1));
        self.select_column(Some(column), column_count)
    }

    pub fn select_column_right(&mut self, column_count: usize) -> bool {
        if column_count == 0 {
            return self.select_column(None, 0);
        }
        let column = self
            .selected_column
            .filter(|column| *column < column_count)
            .map_or(0, |column| column.saturating_add(1).min(column_count - 1));
        self.select_column(Some(column), column_count)
    }

    pub(crate) fn ensure_selection_visible(
        &mut self,
        viewport_height: usize,
        policy: TreeScrollPolicy,
    ) {
        if !self.selection_needs_visibility {
            return;
        }
        let Some(selected) = self.selected_index() else {
            self.selection_needs_visibility = false;
            return;
        };
        let height = viewport_height.max(1);
        match policy {
            TreeScrollPolicy::KeepInView => {
                if selected < self.offset {
                    self.offset = selected;
                } else if selected >= self.offset.saturating_add(height) {
                    self.offset = selected.saturating_add(1).saturating_sub(height);
                }
            }
            TreeScrollPolicy::CenterOnSelect => {
                self.offset = selected.saturating_sub(height / 2);
            }
        }
        self.offset = self
            .offset
            .min(self.projection.len().saturating_sub(height));
        self.selection_needs_visibility = false;
    }

    pub(crate) fn clamp_offset_to_viewport(&mut self, viewport_height: usize) {
        let maximum = self.projection.len().saturating_sub(viewport_height.max(1));
        self.offset = self.offset.min(maximum);
    }

    pub(crate) const fn ensure_column_visible(
        &mut self,
        start: u16,
        width: u16,
        viewport_width: u16,
    ) {
        if !self.column_needs_visibility || viewport_width == 0 {
            return;
        }
        let end = start.saturating_add(width);
        if start < self.horizontal_offset {
            self.horizontal_offset = start;
        } else if end > self.horizontal_offset.saturating_add(viewport_width) {
            self.horizontal_offset = end.saturating_sub(viewport_width);
        }
        self.column_needs_visibility = false;
    }

    fn set_selection(&mut self, selected_row: Option<usize>) -> bool {
        let (selected_row, selected) = match selected_row {
            Some(index) if index >= self.projection.len() => (None, None),
            Some(index) => {
                let Some(node) = self.projection.rows()[index].node() else {
                    return false;
                };
                (Some(index), Some(node.id()))
            }
            None => (None, None),
        };
        let changed = self.selected != selected || self.selected_row != selected_row;
        self.selected = selected;
        self.selected_row = selected_row;
        if changed {
            self.selection_needs_visibility = selected.is_some();
        }
        changed
    }
}
