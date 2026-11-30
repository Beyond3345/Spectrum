//! Each region's boundary and area, and where its text sits: 2.8's `venn.check.ts` ported.

use super::super::geometry::{
    Arc, Circle, circles_of, frame_of, label_point, mask_of, region_loops,
};
use std::f64::consts::PI;

/// A loop's signed area (anticlockwise positive), from its arcs sampled finely.
fn area(circles: &[Circle], loops: &[Vec<Arc>]) -> f64 {
    let mut total = 0.;
    for loop_arcs in loops {
        let mut points: Vec<(f64, f64)> = Vec::new();
        for arc in loop_arcs {
            let c = circles[arc.c];
            for k in 0..400_i32 {
                let t = ((arc.a + (arc.b - arc.a) * f64::from(k) / 400.) * PI) / 180.;
                points.push((c.x + c.r * t.cos(), c.y + c.r * t.sin()));
            }
        }
        for i in 0..points.len() {
            let (p, q) = (points[i], points[(i + 1) % points.len()]);
            total += (p.0 * q.1 - q.0 * p.1) / 2.;
        }
    }
    total
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= 1e-3,
        "{what}: expected {expected}, got {actual}"
    );
}

#[test]
fn two_sets_are_a_lens_and_two_circles_less_it() {
    // the lens of two circles of radius r, d apart, is 2r² acos(d/2r) − (d/2)√(4r² − d²)
    let two = circles_of(2);
    let (r, d) = (two[0].r, two[1].x - two[0].x);
    let lens = 2. * r * r * (d / (2. * r)).acos() - (d / 2.) * (4. * r * r - d * d).sqrt();
    close(
        area(&two, &region_loops(&two, 3)),
        lens,
        "A and B: the lens",
    );
    close(
        area(&two, &region_loops(&two, 1)),
        PI * r * r - lens,
        "A only: the circle less the lens",
    );
    close(
        area(&two, &region_loops(&two, 2)),
        PI * r * r - lens,
        "B only",
    );
    // outside, going round clockwise: minus the union's area
    close(
        area(&two, &region_loops(&two, 0)),
        -(2. * PI * r * r - lens),
        "outside: round the union, clockwise",
    );
    assert_eq!(
        region_loops(&two, 3)
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>(),
        vec![2],
        "the lens is two arcs, one loop"
    );
    assert!(region_loops(&two, 4).is_empty(), "no third set, no region");
}

#[test]
fn three_sets_make_the_seven_regions_of_the_union() {
    let three = circles_of(3);
    let sizes: Vec<f64> = [1_u32, 2, 4, 3, 5, 6, 7]
        .into_iter()
        .map(|mask| area(&three, &region_loops(&three, mask)))
        .collect();
    assert!(
        sizes.iter().all(|size| *size > 0.),
        "every region is there, anticlockwise"
    );
    close(sizes[0], sizes[1], "A only as B only");
    close(sizes[1], sizes[2], "B only as C only");
    close(sizes[3], sizes[4], "A and B only as A and C only");
    let union = -area(&three, &region_loops(&three, 0));
    close(sizes.iter().sum::<f64>(), union, "the seven make the union");
    // the union by inclusion and exclusion: three circles, less three lenses, plus the middle
    let r = three[0].r;
    let lens = 2. * r * r * ((3_f64).sqrt() / (2. * r)).acos()
        - ((3_f64).sqrt() / 2.) * (4. * r * r - 3.).sqrt();
    close(
        sizes.iter().sum::<f64>(),
        3. * PI * r * r - 3. * lens + sizes[6],
        "inclusion and exclusion",
    );
}

#[test]
fn each_regions_text_is_inside_it() {
    let three = circles_of(3);
    let frame = frame_of(&three, &[]);
    for mask in [0_u32, 1, 2, 3, 4, 5, 6, 7] {
        assert_eq!(
            mask_of(&three, label_point(&three, mask, frame, &[])),
            mask,
            "text for region {mask} is in it"
        );
    }
    let two = circles_of(2);
    let at = label_point(&two, 3, frame_of(&two, &[]), &[]);
    assert!(at.x.abs() < 1e-9, "the lens's text in the middle: {at:?}");
}
