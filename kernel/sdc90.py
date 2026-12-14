from pathlib import Path
import sys


def retime(source: str) -> str:
    if source.count("qcom,mdss_dsi_sdc_lightman_video {") != 1:
        raise ValueError("Expected Samsung Lightman device tree")
    for old, new in (
        ("qcom,mdss-dsi-max-refresh-rate = <72>;", "qcom,mdss-dsi-max-refresh-rate = <90>;"),
        ("qcom,mdss-dsi-panel-framerate = <72>;", "qcom,mdss-dsi-panel-framerate = <90>;"),
        ("00 17 06 05 21 20 06 06 04 03 04 00", "00 1d 08 07 2a 28 08 08 05 04 05 00"),
        ("qcom,mdss-dsi-t-clk-post = <0xc>;", "qcom,mdss-dsi-t-clk-post = <0xf>;"),
        ("qcom,mdss-dsi-t-clk-pre = <0x26>;", "qcom,mdss-dsi-t-clk-pre = <0x30>;"),
    ):
        if source.count(old) != 1:
            raise ValueError("Unexpected panel timing, refusing to retime")
        source = source.replace(old, new)
    return source


if __name__ == "__main__":
    path = Path(sys.argv[1]) / "arch/arm64/boot/dts/oculus/dsi-panel-sdc-lightman-video.dtsi"
    path.write_bytes(retime(path.read_text(encoding="utf-8")).encode("utf-8"))
