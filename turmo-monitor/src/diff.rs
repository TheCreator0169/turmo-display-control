//! Port of libre_panel.render.renderer.changed_regions: the parts that changed, as few boxes.
pub type Box4 = (u32, u32, u32, u32);

/// `prev`/`cur` are RGB888, `w*h*3` bytes. `None` prev = first frame.
pub fn changed_regions(prev: Option<&[u8]>, cur: &[u8], w: u32, h: u32, gap: u32, most: usize) -> Vec<Box4> {
    let Some(prev) = prev else { return vec![(0, 0, w, h)] };
    let (wu, hu) = (w as usize, h as usize);
    let row = |y: usize| y * wu * 3..(y + 1) * wu * 3;
    // bounding box of every differing pixel
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
    for y in 0..hu {
        let (a, b) = (&prev[row(y)], &cur[row(y)]);
        if a == b { continue; }
        let first = a.iter().zip(b).position(|(p, q)| p != q).unwrap() / 3;
        let last = a.iter().zip(b).rposition(|(p, q)| p != q).unwrap() / 3;
        x0 = x0.min(first as u32); x1 = x1.max(last as u32 + 1);
        y0 = y0.min(y as u32); y1 = y1.max(y as u32 + 1);
    }
    if x1 == 0 { return vec![]; }
    let whole = (x0, y0, x1, y1);
    let (bw, bh) = ((x1 - x0) as usize, (y1 - y0) as usize);
    // changed[y][x] inside the bounding box
    let mut changed = vec![false; bw * bh];
    for y in 0..bh {
        let r = row(y0 as usize + y);
        let (a, b) = (&prev[r.clone()], &cur[r]);
        for x in 0..bw {
            let i = (x0 as usize + x) * 3;
            changed[y * bw + x] = a[i..i + 3] != b[i..i + 3];
        }
    }
    // indices of set flags merged into runs when the gap to the previous one is <= gap
    let runs = |flags: &mut dyn Iterator<Item = bool>| -> Vec<(usize, usize)> {
        let mut found: Vec<(usize, usize)> = vec![];
        for (i, f) in flags.enumerate() {
            if !f { continue; }
            match found.last_mut() {
                Some(l) if i - l.1 <= gap as usize => l.1 = i + 1,
                _ => found.push((i, i + 1)),
            }
        }
        found
    };
    let mut boxes: Vec<Box4> = vec![];
    for (top, bottom) in runs(&mut (0..bh).map(|y| changed[y * bw..(y + 1) * bw].iter().any(|&c| c))) {
        for (left, right) in runs(&mut (0..bw).map(|x| (top..bottom).any(|y| changed[y * bw + x]))) {
            boxes.push((x0 + left as u32, y0 + top as u32, x0 + right as u32, y0 + bottom as u32));
        }
    }
    if boxes.len() > 8 * most { return vec![whole]; }
    let joined = |a: Box4, b: Box4| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3));
    let area = |b: Box4| (b.2 - b.0) as i64 * (b.3 - b.1) as i64;
    while boxes.len() > most {
        let (mut bi, mut bj, mut best) = (0, 1, i64::MAX);
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let cost = area(joined(boxes[i], boxes[j])) - area(boxes[i]) - area(boxes[j]);
                if cost < best { (bi, bj, best) = (i, j, cost); }
            }
        }
        boxes[bi] = joined(boxes[bi], boxes[bj]);
        boxes.remove(bj);
    }
    boxes
}

#[cfg(test)]
mod tests {
    use super::*;
    fn px(f: &mut [u8], w: u32, x: u32, y: u32) { f[((y * w + x) * 3) as usize] = 9; }
    #[test] fn identical_and_first() {
        let a = vec![0u8; 100 * 100 * 3];
        assert!(changed_regions(Some(&a), &a, 100, 100, 24, 4).is_empty());
        assert_eq!(changed_regions(None, &a, 100, 100, 24, 4), vec![(0, 0, 100, 100)]);
    }
    #[test] fn two_far_corners_stay_two_boxes() {
        let a = vec![0u8; 200 * 200 * 3];
        let mut b = a.clone();
        px(&mut b, 200, 2, 3);
        px(&mut b, 200, 190, 180);
        assert_eq!(changed_regions(Some(&a), &b, 200, 200, 24, 4), vec![(2, 3, 3, 4), (190, 180, 191, 181)]);
    }
    #[test] fn five_boxes_join_to_four() {
        let a = vec![0u8; 400 * 400 * 3];
        let mut b = a.clone();
        for k in 0..5 { px(&mut b, 400, 10 + k * 80, 10 + k * 80); }
        assert_eq!(changed_regions(Some(&a), &b, 400, 400, 24, 4).len(), 4);
    }
}
