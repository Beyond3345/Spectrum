//! The plot starters as defined by Spectrum 2.8.1.

use super::model::{Annotation, AnnotationKind, PlotModel, Series, Source};

pub fn normal_curve() -> PlotModel {
    PlotModel {
        series: vec![Series {
            expr: "exp(-x^2/2)/sqrt(2*pi)".into(),
            from: "-3.5".into(),
            to: "3.5".into(),
            colour: "#1f4e9c".into(),
            ..Series::new("s1")
        }],
        xlabel: "$z$".into(),
        ylabel: "$\\varphi(z)$".into(),
        xmin: "-3.5".into(),
        xmax: "3.5".into(),
        ymin: "0".into(),
        ymax: "0.45".into(),
        grid: "none".into(),
        width: "9".into(),
        annotations: vec![
            Annotation {
                id: "a1".into(),
                kind: AnnotationKind::Area,
                series: "s1".into(),
                at: "1.645".into(),
                to: "3.5".into(),
                colour: "#1f4e9c".into(),
                ..Annotation::default()
            },
            Annotation {
                id: "a2".into(),
                kind: AnnotationKind::Label,
                series: "s1".into(),
                at: "1.9".into(),
                text: "$\\alpha = 0.05$".into(),
                place: "above right".into(),
                ..Annotation::default()
            },
        ],
        xticks: "-3; -2; -1; 0; 1; 1.645 = $z_{\\alpha}$; 3".into(),
        height: "5.5".into(),
        ..PlotModel::default()
    }
}

pub fn bode_magnitude() -> PlotModel {
    PlotModel {
        series: vec![
            Series {
                expr: "-10*log10(1+(x/100)^2)".into(),
                from: "1".into(),
                to: "10000".into(),
                samples: 200.,
                legend: "Exact".into(),
                ..Series::new("s1")
            },
            Series {
                source: Source::Points,
                legend: "Asymptotes".into(),
                line: "dashed".into(),
                points: "1, 0\n100, 0\n10000, -40".into(),
                colour: "#000000".into(),
                ..Series::new("s2")
            },
        ],
        xlabel: "Frequency $\\omega$ (rad/s)".into(),
        ylabel: "Magnitude (dB)".into(),
        xmin: "1".into(),
        xmax: "10000".into(),
        ymin: "-45".into(),
        ymax: "5".into(),
        grid: "both".into(),
        legend_pos: "south west".into(),
        width: "10".into(),
        xmode: "log".into(),
        tick_plain: true,
        xticks: "1; 10; 100 = $\\omega_c$; 1000; 10000".into(),
        height: "6".into(),
        ..PlotModel::default()
    }
}

pub fn damped_oscillation() -> PlotModel {
    PlotModel {
        series: vec![
            Series {
                expr: "exp(-0.3*x)*cos(2*x)".into(),
                from: "0".into(),
                to: "12".into(),
                samples: 300.,
                ..Series::new("s1")
            },
            Series {
                expr: "exp(-0.3*x)".into(),
                from: "0".into(),
                to: "12".into(),
                line: "dashed".into(),
                colour: "#9e9e9e".into(),
                ..Series::new("s2")
            },
            Series {
                expr: "-exp(-0.3*x)".into(),
                from: "0".into(),
                to: "12".into(),
                line: "dashed".into(),
                colour: "#9e9e9e".into(),
                ..Series::new("s3")
            },
        ],
        xlabel: "$t$".into(),
        ylabel: "$x(t)$".into(),
        xmin: "0".into(),
        xmax: "12".into(),
        ymin: "-1.1".into(),
        ymax: "1.1".into(),
        grid: "none".into(),
        width: "10".into(),
        height: "5".into(),
        ..PlotModel::default()
    }
}

pub fn polar_rose() -> PlotModel {
    PlotModel {
        series: vec![Series {
            source: Source::Polar,
            expr: "cos(3*t)".into(),
            from: "0".into(),
            to: "pi".into(),
            samples: 300.,
            ..Series::new("s1")
        }],
        xmin: "-1.2".into(),
        xmax: "1.2".into(),
        ymin: "-1.2".into(),
        ymax: "1.2".into(),
        grid: "none".into(),
        width: "7".into(),
        axes: "sketch".into(),
        equal: true,
        ..PlotModel::default()
    }
}

pub fn lissajous() -> PlotModel {
    PlotModel {
        series: vec![Series {
            source: Source::Parametric,
            expr: "sin(2*t)".into(),
            from: "0".into(),
            to: "2*pi".into(),
            samples: 400.,
            expr_x: "sin(3*t)".into(),
            ..Series::new("s1")
        }],
        xmin: "-1.2".into(),
        xmax: "1.2".into(),
        ymin: "-1.2".into(),
        ymax: "1.2".into(),
        grid: "none".into(),
        width: "7".into(),
        axes: "sketch".into(),
        equal: true,
        ..PlotModel::default()
    }
}

pub fn conics() -> PlotModel {
    PlotModel {
        series: vec![
            Series {
                source: Source::Parametric,
                expr: "sin(t)".into(),
                from: "0".into(),
                to: "2*pi".into(),
                samples: 200.,
                legend: "$\\frac{x^2}{4} + y^2 = 1$".into(),
                colour: "#1f4e9c".into(),
                expr_x: "2*cos(t)".into(),
                ..Series::new("s1")
            },
            Series {
                source: Source::Parametric,
                expr: "sinh(t)".into(),
                from: "-1.8".into(),
                to: "1.8".into(),
                samples: 200.,
                legend: "$x^2 - y^2 = 1$".into(),
                colour: "#c62828".into(),
                expr_x: "cosh(t)".into(),
                ..Series::new("s2")
            },
            Series {
                source: Source::Parametric,
                expr: "sinh(t)".into(),
                from: "-1.8".into(),
                to: "1.8".into(),
                samples: 200.,
                colour: "#c62828".into(),
                expr_x: "-cosh(t)".into(),
                ..Series::new("s3")
            },
            Series {
                source: Source::Parametric,
                expr: "t^2/4".into(),
                from: "-3.5".into(),
                to: "3.5".into(),
                samples: 200.,
                legend: "$x^2 = 4y$".into(),
                colour: "#2e7d32".into(),
                expr_x: "t".into(),
                ..Series::new("s4")
            },
        ],
        xmin: "-4".into(),
        xmax: "4".into(),
        ymin: "-3".into(),
        ymax: "3".into(),
        grid: "none".into(),
        width: "9".into(),
        axes: "centre".into(),
        equal: true,
        ..PlotModel::default()
    }
}

pub fn phase_portrait() -> PlotModel {
    PlotModel {
        series: vec![
            Series {
                source: Source::Quiver,
                expr: "-x - 0.4*y".into(),
                from: "-2.5".into(),
                to: "2.5".into(),
                samples: 15.,
                expr_x: "y".into(),
                normalise: true,
                colour: "#9e9e9e".into(),
                ..Series::new("s1")
            },
            Series {
                source: Source::Parametric,
                expr: "2*exp(-0.2*t)*(-0.2*cos(0.9798*t) - 0.9798*sin(0.9798*t))".into(),
                from: "0".into(),
                to: "20".into(),
                samples: 400.,
                colour: "#1f4e9c".into(),
                expr_x: "2*exp(-0.2*t)*cos(0.9798*t)".into(),
                ..Series::new("s2")
            },
        ],
        ylabel: "$\\dot{x}$".into(),
        xmin: "-2.5".into(),
        xmax: "2.5".into(),
        ymin: "-2.5".into(),
        ymax: "2.5".into(),
        grid: "none".into(),
        width: "8".into(),
        equal: true,
        ..PlotModel::default()
    }
}

pub fn stress_strain() -> PlotModel {
    PlotModel {
        series: vec![
            Series {
                source: Source::Points,
                points: "0, 0\n1, 3".into(),
                colour: "#000000".into(),
                ..Series::new("s1")
            },
            Series {
                source: Source::Points,
                points: "1, 3\n3, 3.1\n5, 3.6\n6.5, 3.9\n9, 4.2\n11, 3.9\n12, 3.3".into(),
                colour: "#000000".into(),
                smooth: true,
                ..Series::new("s2")
            },
            Series {
                source: Source::Points,
                line: "dashed".into(),
                points: "5, 3.6\n3.8, 0".into(),
                colour: "#000000".into(),
                ..Series::new("s3")
            },
            Series {
                source: Source::Points,
                line: "none".into(),
                marks: true,
                points: "1, 3 = Yield\n5, 3.6 = Unloading\n9, 4.2 = Ultimate\n12, 3.3 = Fracture"
                    .into(),
                colour: "#000000".into(),
                mark: "*".into(),
                ..Series::new("s4")
            },
        ],
        xlabel: "Strain $\\varepsilon$".into(),
        ylabel: "Stress $\\sigma$".into(),
        xmin: "0".into(),
        xmax: "13.5".into(),
        ymin: "0".into(),
        ymax: "5".into(),
        grid: "none".into(),
        width: "9".into(),
        annotations: vec![
            Annotation {
                id: "a1".into(),
                kind: AnnotationKind::Area,
                series: "s1".into(),
                at: "0".into(),
                to: "1".into(),
                ..Annotation::default()
            },
            Annotation {
                id: "a2".into(),
                kind: AnnotationKind::Area,
                series: "s2".into(),
                at: "1".into(),
                to: "12".into(),
                ..Annotation::default()
            },
        ],
        xticks: "3.8 = $\\varepsilon_p$".into(),
        axes: "sketch".into(),
        height: "6".into(),
        ..PlotModel::default()
    }
}

pub fn grading_curve() -> PlotModel {
    PlotModel {
series: vec![Series {
source: Source::Points,
legend: "ASTM C33 limits".into(),
line: "dashed".into(),
points: "0.15, 10\n0.3, 30\n0.6, 60\n1.18, 85\n2.36, 100\n4.75, 100\n9.5, 100".into(),
colour: "#2e7d32".into(),
..Series::new("s1")
},Series {
source: Source::Points,
line: "dashed".into(),
points: "0.15, 0\n0.3, 5\n0.6, 25\n1.18, 50\n2.36, 80\n4.75, 95\n9.5, 100".into(),
colour: "#2e7d32".into(),
..Series::new("s2")
},Series {
source: Source::Points,
legend: "Sample".into(),
marks: true,
points: "0.15, 5 = 5\n0.3, 21 = 21\n0.6, 47 = 47\n1.18, 73 = 73\n2.36, 90 = 90\n4.75, 98 = 98".into(),
mark: "*".into(),
colour: "#1f4e9c".into(),
..Series::new("s3")
}],
xlabel: "Sieve opening (mm)".into(),
ylabel: "Passing (%)".into(),
xmin: "0.1".into(),
xmax: "10".into(),
ymin: "0".into(),
ymax: "105".into(),
legend_pos: "below".into(),
width: "11".into(),
annotations: vec![Annotation {
id: "a1".into(),
kind: AnnotationKind::Area,
series: "s1".into(),
series2: "s2".into(),
colour: "#66bb6a".into(),
..Annotation::default()
}],
xmode: "log".into(),
xticks: "0.15; 0.3; 0.6; 1.18; 2.36; 4.75; 9.5".into(),
yticks: "0; 20; 40; 60; 80; 100".into(),
tick_plain: true,
height: "7".into(),
..PlotModel::default()
}
}

pub fn signal_sketch() -> PlotModel {
    PlotModel {
        series: vec![Series {
            source: Source::Signal,
            from: "0".into(),
            to: "6".into(),
            signal: "square".into(),
            amplitude: "1".into(),
            period: "2".into(),
            duty: "0.5".into(),
            ..Series::new("s1")
        }],
        xlabel: "$t$".into(),
        ylabel: "$v(t)$".into(),
        ymin: "-1.5".into(),
        ymax: "1.5".into(),
        grid: "none".into(),
        width: "8".into(),
        axes: "sketch".into(),
        ..PlotModel::default()
    }
}

pub fn slope_field() -> PlotModel {
    PlotModel {
        series: vec![Series {
            source: Source::Quiver,
            expr: "x - y".into(),
            samples: 15.,
            expr_x: "1".into(),
            normalise: true,
            ..Series::new("s1")
        }],
        grid: "none".into(),
        ..PlotModel::default()
    }
}
