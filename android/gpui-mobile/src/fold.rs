/// Inset to the larger uninterrupted pane. Ignore stale bounds from before a
/// rotation. A zero-width fold still separates panes in a half-open posture.
pub(crate) fn insets(
    width: i32,
    height: i32,
    [left, top, right, bottom]: [i32; 4],
) -> (i32, i32, i32, i32) {
    if top == 0 && bottom == height && 0 < left && left <= right && right < width {
        if left >= width - right {
            return (0, 0, width - left, 0);
        }
        return (right, 0, 0, 0);
    }
    if left == 0 && right == width && 0 < top && top <= bottom && bottom < height {
        if top >= height - bottom {
            return (0, 0, 0, height - top);
        }
        return (0, bottom, 0, 0);
    }
    (0, 0, 0, 0)
}

#[cfg(test)]
mod tests {
    use super::insets;

    #[test]
    fn book_and_tabletop_avoid_the_separating_edge() {
        assert_eq!(insets(1200, 900, [590, 0, 610, 900]), (0, 0, 610, 0));
        assert_eq!(insets(1200, 900, [400, 0, 410, 900]), (410, 0, 0, 0));
        assert_eq!(insets(900, 1200, [0, 600, 900, 600]), (0, 0, 0, 600));
        assert_eq!(insets(900, 1200, [0, 510, 900, 530]), (0, 530, 0, 0));
    }

    #[test]
    fn flat_and_rotated_windows_release_the_old_pane() {
        assert_eq!(insets(900, 1200, [590, 0, 610, 900]), (0, 0, 0, 0));
        assert_eq!(insets(1200, 900, [0; 4]), (0, 0, 0, 0));
    }
}
