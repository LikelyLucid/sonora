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

/// The other pane, clipped to the system content area. Coordinates are physical
/// edges, so even a wide hinge is excluded from both panes.
pub(crate) fn companion(
    width: i32,
    height: i32,
    fold: [i32; 4],
    [mut x, mut y, mut r, mut b]: [i32; 4],
) -> Option<[i32; 4]> {
    match insets(width, height, fold) {
        (l, _, _, _) if l > 0 => r = r.min(fold[0]),
        (_, t, _, _) if t > 0 => b = b.min(fold[1]),
        (_, _, right, _) if right > 0 => x = x.max(fold[2]),
        (_, _, _, bottom) if bottom > 0 => y = y.max(fold[3]),
        _ => return None,
    }
    (x < r && y < b).then_some([x, y, r, b])
}

#[test]
fn companion_excludes_bars_hinges_and_stale_folds() {
    let area = [0, 30, 1200, 850];
    assert_eq!(
        companion(1200, 900, [400, 0, 420, 900], area),
        Some([0, 30, 400, 850])
    );
    assert_eq!(
        companion(1200, 900, [0, 450, 1200, 450], area),
        Some([0, 450, 1200, 850])
    );
    assert_eq!(companion(1200, 900, [0; 4], area), None);
    assert_eq!(companion(900, 1200, [400, 0, 420, 900], area), None);
}
