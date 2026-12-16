"""Generate original JWW inputs for JWK registration experiments."""

import argparse
from pathlib import Path

import ezjww

CASES = {
    "mixed": 1,
    "mixedfont": 1,
    "mixed50": 50,
    "mixed025": 0.25,
    "shape": 1,
    "textsize": 1,
}


def make_input(case: str, scale: float, target: Path) -> None:
    d = ezjww.new()
    d.options["memo"] = "検査A\r\n参考B"
    for g in d.options["layer_groups"]:
        g["scale"] = scale
    m = d.modelspace()
    m.add_line((10, 20), (40, 20))
    m.add_line((10, 20), (10, 40))
    if case.startswith("mixed"):
        m.add_line(
            (-70, 10),
            (-10, -25),
            jwwattribs={"layer_group": 2, "layer": 7, "pen_style": 3, "pen_color": 4},
        )
        m.add_arc(
            (-30, 30),
            8,
            30,
            210,
            jwwattribs={"pen_color": 3, "pen_style": 2, "layer": 10},
        )
        m.add_ellipse(
            (45, -30),
            10,
            0.5,
            tilt_angle=30,
            start_angle=15,
            sweep_angle=245,
            jwwattribs={"pen_color": 2, "layer": 8},
        )
        m.add_point(
            (-75, -35), jwwattribs={"layer_group": 1, "layer": 5, "pen_color": 4}
        )
        m.add_text(
            "配管A12", (-60, 0), text_type=3, jwwattribs={"layer_group": 2, "layer": 4}
        )
        font = "ＭＳ ゴシック" if case == "mixedfont" else "ＭＳ 明朝"
        m.add_text("ABCｶﾅ", (-15, -30), text_type=2, angle=90, font_name=font)
    if case == "shape":
        m.add_circle((-50, 35), 13)
        m.add_ellipse((30, -35), 20, 0.375, tilt_angle=75)
        m.add_arc((-12.125, -22.25), 9.5, 330, 60, tilt_angle=10)
        m.add_line(
            (-60, 0),
            (-63, -42),
            jwwattribs={"layer_group": 3, "layer": 11, "pen_style": 9, "pen_color": 9},
        )
    if case == "textsize":
        m.add_text("自由", (-50, 0), text_type=0, size_x=6, size_y=3, spacing=0.25)
        m.add_text("あ𠮷い", (30, 0), text_type=3)

    path = target / (case + ".jww")
    if path.exists():
        raise FileExistsError(path)
    d.saveas(path)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="a new directory")
    output = parser.parse_args().output
    output.mkdir(parents=True)
    for case, scale in CASES.items():
        make_input(case, scale, output)
