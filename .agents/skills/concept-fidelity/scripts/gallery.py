"""Offline comparison book for the Aurelia walkthrough. Uses the original PNGs."""
from html import escape
import json
import os
from pathlib import Path
import sys
from urllib.parse import quote

import review

# Seconds in the scripted 30 fps tour. Confirm the speaker before using a frame as evidence.
DIALOGUE = {
    "mara": ("Mara", "Farolera del puente sur", 4),
    "teo": ("Teo", "Carpintero de ribera", 60),
    "alba": ("Alba", "Posadera del mercado", 86),
    "ines": ("Inés", "Escribana del puerto", 72),
}
# These two historical sheets keep their own order even if approved.json changes.
ORIGINAL_CAST = ("silver", "mara", "teo", "alba", "ines")
FRONT = "front/lineup_00.png"
PORTRAIT = "portrait/lineup_00.png"

HEADER = """<!doctype html>
<html lang="es"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Aurelia · Revisión de personajes</title>
<style>
*{box-sizing:border-box}
html{background:#101e2a;color:#f8f3e8;font:16px/1.5 system-ui;--gold:#f4ca88;--line:#354859}
body{margin:auto;padding:30px clamp(14px,4vw,60px) 48px;max-width:1380px}
header,.identity{display:flex;flex-wrap:wrap;align-items:baseline;justify-content:space-between;gap:6px 24px}
h1,h2{font:normal clamp(34px,4vw,54px)/1.1 Georgia,serif;margin:8px 0 16px}
h2{font-size:34px;margin:0}
small,h3,figcaption{font-size:12px;letter-spacing:.12em;text-transform:uppercase;font-weight:650}
small,h3,.current figcaption{color:var(--gold)}
h3{margin:0 0 14px}
a{color:inherit;text-underline-offset:4px}
a:hover{color:var(--gold)}
a:focus-visible,input:focus-visible+label{outline:3px solid var(--gold);outline-offset:4px}
main{display:flex;flex-wrap:wrap;align-items:flex-start;border-top:1px solid var(--line)}
input{position:absolute;width:1px;height:1px;opacity:0}
label{flex:1;cursor:pointer;text-align:center;padding:12px 4px;font-weight:600;
color:#c4d2df;border-bottom:2px solid var(--line)}
label:hover{background:#1b3041}
input:checked+label{color:var(--gold);border-color:currentColor;background:#203647}
section{display:none;width:100%}
.identity{justify-content:flex-start;align-items:center;margin:24px 0 16px;color:#c4d2df}
.identity h2{color:#f8f3e8}
.findings{border-left:3px solid #e4a188;padding:8px 16px;background:#1b2c3b;margin:20px 0}
.findings h3{margin:0;color:#f9bda5}
.findings p{color:#f7f0e6}
.faces,.grid,.figures,.pair{display:grid;gap:clamp(10px,1.5vw,20px);align-items:start}
.faces{grid-auto-columns:minmax(0,1fr);grid-auto-flow:column;max-width:100%}
.faces:has(figure:only-child){max-width:400px}
.grid,.pair{grid-template-columns:1fr 1fr}
.figures{grid-template-columns:3.3fr 2fr}
.figures .pair:only-child{grid-column:1/-1;max-width:480px}
.grid,.figures,aside,footer{margin-top:28px;border-top:1px solid var(--line);padding-top:22px}
figure{margin:0;min-width:0}
figcaption{display:flex;justify-content:space-between;gap:3px;color:#d2dee8;margin-bottom:9px}
figcaption::after{content:"↗";color:var(--gold)}
figure a{display:block;position:relative;overflow:hidden;border-radius:5px;background:#1c3047}
figure a:hover{outline:2px solid var(--gold);outline-offset:2px}
img{display:block;width:100%}
.reference a{aspect-ratio:2.05}.lower a{aspect-ratio:1.96}
.lower img{position:absolute;bottom:0}
.faces a{aspect-ratio:1}.pair a{aspect-ratio:5/11}
.faces img,.pair img{width:var(--w);left:var(--x);position:absolute;bottom:0}
.front img{top:0}.back img{top:-100%}
/* Include the whole lamp on the two sides of the continuous lineup. */
.pair:has(.lantern) a{aspect-ratio:5/9.9}
.pair:has(.lantern) img{width:calc(var(--w)*.9)}
.lantern img{left:calc((var(--x) + 30%)*.9)}
.pair:has(.lantern) .back img{left:calc((var(--x) - 10%)*.9)}
p,ul,nav{color:#c4d2df;font-size:14px}
p{margin:8px 0}
ul{padding-left:18px;columns:2;column-gap:48px;margin:0}
li{break-inside:avoid;margin-bottom:8px}
li::marker{color:var(--gold)}
nav{display:flex;flex-wrap:wrap;gap:12px 24px}
@media(max-width:800px){
.grid,.figures{grid-template-columns:1fr;gap:22px}
.pair{width:100%;max-width:480px;justify-self:center}
ul{columns:1}
.identity{margin-top:18px;gap:4px 14px}
}
@media(max-width:620px){
body{padding-top:18px}
header p{display:none}
label{font-size:14px}
figcaption{font-size:11px;letter-spacing:.04em}
.faces figcaption{display:grid;align-content:end;text-align:center;line-height:1.35;
min-height:2.7em;text-wrap:balance}
.faces figcaption::after{display:none}
.identity{font-size:14px}
}
</style></head><body>
<small>Silver &nbsp; / &nbsp; Modelos en revisión</small>
<header><h1>Personajes de Aurelia</h1><p>Abrí cada imagen para ver la lámina completa.</p></header>
<main aria-label="Seleccionar personaje">"""


def art_link(folder, filename):
    path = (review.ART / filename).resolve()
    path.relative_to(review.ART.resolve())
    if not path.is_file():
        return None
    return quote(Path(os.path.relpath(path, folder)).as_posix())


def figure(url, caption, name, kind="", crop=None):
    style = ""
    if crop:
        index, count = crop
        style = f' style="--w:{count*100}%;--x:{-index*100}%"'
    return (f'<figure class="{kind}"{style}><figcaption>{caption}</figcaption>'
            f'<a href="{url}"><img src="{url}" alt="{name} · {caption}"></a></figure>')


def findings(folder, who):
    """Show objections immediately, even before a formal review is complete."""
    notes = []
    for role in review.ROLES:
        path = folder / f"{who}-{role}.json"
        if path.is_file():
            data = json.loads(path.read_bytes())
            if data.get("who") != who:
                raise ValueError(f"Unexpected character in {path.name}")
            for item in data.get("defects") or []:
                notes.append(f"<p>{escape(str(item))}</p>")
    if not notes:
        return ""
    return ('<div class="findings"><h3>Requiere correcciones</h3>'
            + "".join(notes) + "</div>")


def generate(folder):
    cast = review.approved()
    count = len(cast) + 1  # Silver first
    tabs, bodies, selectors = [], [], []
    for i, (who, spec) in enumerate(cast.items(), 1):
        name, role, time = DIALOGUE.get(who, (who.replace("_", " ").title(), "", None))
        name, role = escape(name), escape(role)
        row = spec["variant"]
        rel = art_link(folder, spec["sheet"])
        if not rel:
            raise ValueError(spec["sheet"])
        tabs.append(f'<input type="radio" name="person" id="t{i}" aria-controls="p{i}"'
                    f'{" checked" if i == 1 else ""}><label for="t{i}">{name} · {row}</label>')
        selectors.append(f"#t{i}:checked~#p{i}")
        notes = "".join(f"<li>{escape(note)}</li>" for note in spec["landmarks"])

        portraits = []
        if who in ORIGINAL_CAST:
            original = ORIGINAL_CAST.index(who), len(ORIGINAL_CAST)
            for file, caption in (("engine-before", "Motor anterior"),
                                  ("author-paintover", "Objetivo de acabado")):
                url = art_link(folder, f"turnarounds/{file}.png")
                if url:
                    portraits.append(figure(url, caption, name, crop=original))
        # lineup --back stacks front and back (each 11/5 cells tall), then square portraits.
        current = i, count
        if (folder / PORTRAIT).is_file():  # --faces without Silver
            portraits.append(figure(PORTRAIT, "Motor actual", name, "current", (i - 1, len(cast))))
        else:
            portraits.append(figure(FRONT, "Motor actual", name, "current", current))
        # The front row is one continuous scene. Mara's lantern extends into Silver's column.
        front = "front lantern" if who == "mara" else "front"
        turn = art_link(folder, f"turnarounds/{who}.png")
        study = figure(turn, "Estudio de giro · Cuatro vistas", name) if turn else ""
        dialogue = ""
        if time is not None:
            frame = f"game/frame_{time * 30:05d}.png"
            if not (folder / frame).is_file():
                raise ValueError(frame)
            dialogue = figure(frame, f"Diálogo en el juego · {time} s", name)
        bodies.append(f"""
<section id="p{i}" aria-labelledby="name{i}">
<div class="identity"><h2 id="name{i}">{name}</h2>{role}</div>
<div class="faces">{"".join(portraits)}</div>
{findings(folder, who)}
<div class="figures">{study}<div class="pair">
{figure(FRONT, "Frente", name, front, current)}
{figure(FRONT, "Espalda", name, "back", current)}
</div></div>
<div class="grid"><div>
{figure(rel, f"Boceto elegido · Variante {row}", name, "reference lower" if row == "B" else "reference")}
<p><a href="{rel}">Ver ambas variantes</a></p></div>{dialogue}</div>
<aside><h3>Rasgos a comprobar</h3><ul>{notes}</ul></aside></section>""")

    links = {
        "Frente, espalda y rostros con Silver": "front",
        "Retrato frontal": "portrait", "Retrato a −45°": "portrait_left",
        "Retrato a +45°": "portrait_right", "Retrato a −90°": "portrait_profile",
        "Retrato a +90°": "portrait_reverse",
        "Tres cuartos izquierdo": "three_left", "Tres cuartos derecho": "three_right",
        "Perfil izquierdo": "left", "Perfil derecho": "right", "Sonrisa": "smile",
        "Parpadeo": "blink", "Gestos": "talk", "Luz de nivel": "level",
        "Marcha de frente": "moving_front", "Marcha de espalda": "moving_back",
    }
    styles = ",".join(selectors) + "{display:block}"
    parts = [HEADER.replace("</style>", styles + "</style>"), *tabs, *bodies,
             "</main><footer><h3>Pruebas del elenco</h3><nav>"]
    for title, view in links.items():
        kind = "motion" if view.startswith("moving") else "lineup"
        url = f"{view}/{kind}_00.png"
        if (folder / url).is_file():
            parts.append(f'<a href="{url}">{title}</a>')
    parts.append("</nav></footer></body></html>")
    (folder / "index.html").write_text("\n".join(parts), encoding="utf8")


if __name__ == "__main__":
    generate(Path(sys.argv[1]).resolve())
