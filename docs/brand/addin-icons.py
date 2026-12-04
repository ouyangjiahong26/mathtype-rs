"""加载项功能区 19 个按钮图标，32 网格线稿。

    python3 docs/brand/addin-icons.py

导出到 apps/wps-addin/images/ 与 apps/libreoffice-addin/extension/images/，
两处文件相同。每个图标只画一层语义，墨蓝单色，2 单位描边，圆头。
"""
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
OUT_DIRS = [ROOT / "apps/wps-addin/images", ROOT / "apps/libreoffice-addin/extension/images"]
INK = "#032550"

# 共用部件
RADICAL = '<path d="M5 18 L9 18 L13 27 L19 6 L28 6"/>'


def svg(body):
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32">'
        f'<g fill="none" stroke="{INK}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">'
        f"{body}</g></svg>"
    )


# 每个图标：一个函数，返回 body。数字用 7 段笔画而不是字体，保证 32 px 下清楚。
def digit(n, x, y):
    """0.6 倍高的七段数字，占 5×9。"""
    segs = {
        "0": "M0 0H5V9H0Z", "1": "M2 0V9", "2": "M0 0H5V4H0V9H5", "3": "M0 0H5V9H0M0 4H5",
        "4": "M0 0V4H5M5 0V9", "5": "M5 0H0V4H5V9H0", "6": "M5 0H0V9H5V4H0",
        "7": "M0 0H5V9", "8": "M0 0H5V9H0Z M0 4H5", "9": "M5 4H0V0H5V9",
    }
    return f'<path transform="translate({x} {y})" d="{segs[n]}"/>'


def paper(y=4, h=24, x=7, w=18):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2"/>'


ICONS = {
    # 插入公式：一段根号线表示公式，四式的区别在它周围的版面线
    "insert_inline": f'{RADICAL.replace("M5 18 L9 18 L13 27 L19 6 L28 6", "M7 19 L11 19 L15 27 L21 8 L29 8")}'
                     '<path d="M2 16H4M28 16H30"/>',
    "insert_display": f'{RADICAL.replace("M5 18 L9 18 L13 27 L19 6 L28 6", "M7 19 L11 19 L15 27 L21 8 L29 8")}'
                      '<path d="M3 29H29M3 3H29"/>',
    "insert_numbered_right": f'{RADICAL.replace("M5 18 L9 18 L13 27 L19 6 L28 6", "M3 20 L7 20 L11 27 L17 7 L23 7")}'
                             '<path d="M3 29H23M3 3H23"/>'
                             '<path d="M27 12 Q24 16 27 20"/>',
    "insert_numbered_left": f'{RADICAL.replace("M5 18 L9 18 L13 27 L19 6 L28 6", "M9 20 L13 20 L17 27 L23 7 L29 7")}'
                            '<path d="M9 29H29M9 3H29"/>'
                            '<path d="M5 12 Q2 16 5 20"/>',
    # 编号：一对括号包一个数字，占满高度，笔画之间留两格以上
    "chapter_break": '<path d="M10 3 Q4 16 10 29"/><path d="M18 3 Q24 16 18 29"/>'
                     + digit("1", 12, 6)
                     + '<path d="M27 6V26M24 23L27 26L30 23"/>',
    "section_break": '<path d="M10 3 Q4 16 10 29"/><path d="M18 3 Q24 16 18 29"/>'
                     + digit("2", 12, 6)
                     + '<path d="M27 6V26M24 23L27 26L30 23"/>',
    "modify_break": '<path d="M5 16H19"/><path d="M9 12L5 16L9 20"/><path d="M25 6V26" stroke-dasharray="2 3"/>',
    "cross_reference": '<path d="M12 3 Q6 16 12 29"/><path d="M20 3 Q26 16 20 29"/>' + digit("1", 14, 6)
                       + '<path d="M22 26H29M26 23L29 26L26 29"/>',
    "numbering_settings": '<circle cx="16" cy="16" r="10"/>' + digit("1", 14, 12)
                          + '<path d="M16 2V6M16 26V30M2 16H6M26 16H30M6 6L9 9M23 23L26 26M26 6L23 9M9 23L6 26"/>',
    # 编辑与转换
    "edit_equation": '<rect x="4" y="7" width="24" height="18" rx="2"/>'
                     + RADICAL.replace("M5 18 L9 18 L13 27 L19 6 L28 6", "M8 20 L11 20 L14 25 L19 10 L26 10"),
    "copy_equation": '<rect x="4" y="4" width="17" height="17" rx="2"/>'
                     '<rect x="11" y="11" width="17" height="17" rx="2" fill="#FBFAF7"/>'
                     '<path d="M15 20 L18 23 L24 15"/>',
    "to_equation": '<path d="M4 8H13M4 14H11M4 20H13"/>'
                   + RADICAL.replace("M5 18 L9 18 L13 27 L19 6 L28 6", "M17 22 L20 22 L23 27 L28 13"),
    "to_latex": RADICAL.replace("M5 18 L9 18 L13 27 L19 6 L28 6", "M3 22 L7 22 L11 27 L17 8 L24 8")
                 + '<path d="M17 17H29M25 13L29 17L25 21"/>',
    "toggle": '<path d="M6 11H26"/><path d="M22 7L26 11L22 15"/><path d="M26 21H6"/><path d="M10 17L6 21L10 25"/>',
    "export_png": paper() + '<path d="M9 22 L14 15 L18 20 L21 17 L24 22"/><circle cx="20" cy="10" r="1.6"/>',
    "format_equations": '<path d="M5 8H27M5 16H27M5 24H27"/><rect x="20" y="5" width="5" height="6" rx="1" fill="#FBFAF7"/>'
                        '<rect x="12" y="13" width="5" height="6" rx="1" fill="#FBFAF7"/><rect x="22" y="21" width="5" height="6" rx="1" fill="#FBFAF7"/>',
    # 文档
    "batch_convert": paper(4, 24, 11, 14) + '<path d="M4 11 L7 8 L10 11"/><path d="M7 8 V24"/>'
                     '<path d="M28 21 L25 24 L22 21"/><path d="M25 24 V8"/>',
    "export_html": paper() + '<path d="M13 12 L9 16 L13 20"/><path d="M19 12 L23 16 L19 20"/><path d="M17 10 L15 22"/>',
    # 服务
    "check_bridge": '<path d="M11 4V11M21 4V11"/><path d="M8 11H24V16 Q24 21 16 21 Q8 21 8 16Z"/><path d="M16 21V27"/>'
                    '<path d="M19 26 L22 29 L29 21"/>',
}


def main():
    for name, body in ICONS.items():
        text = svg(body)
        for out in OUT_DIRS:
            out.mkdir(parents=True, exist_ok=True)
            subprocess.run(
                ["rsvg-convert", "-w", "32", "-h", "32", "-o", str(out / f"{name}.png")],
                input=text.encode(), check=True,
            )
    print(f"{len(ICONS)} icons written to {len(OUT_DIRS)} directories")


if __name__ == "__main__":
    main()
