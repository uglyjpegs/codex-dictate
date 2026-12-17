"""Render the illustrated README demo with Pillow and Windows fonts."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from math import sin

root = Path(__file__).parent
mint, white, muted = '#66edc3', '#f4f7ff', '#aebacd'
fonts = {}
def frame(i):
    im = Image.new('RGB',(960,320),'#10141e')
    d = ImageDraw.Draw(im)
    def label(x,y,s,c=white,size=22,font='consola'):
        if (font,size) not in fonts:
            fonts[font,size] = ImageFont.truetype(font+'.ttf',size)
        d.text((x,y),s,font=fonts[font,size],fill=c,anchor='lm')
    d.rectangle((0,0,960,55),'#1c2230')
    label(30,27,'>_',mint,26,'consolab')
    label(78,27,'Codex CLI',white,22,'segoeuib')
    label(760,27,'Windows Terminal',muted,19,'segoeui')
    listening = 12 <= i < 49
    waiting = 49 <= i < 60
    text = 'Add a test for empty input'
    if i < 43: draft = ''
    elif i < 60: draft = 'Add a test for empty'
    else: draft = text + ' in Python.'[:max(0,i-67)]
    d.rounded_rectangle((29,86,931,156),10,'#222a3b')
    label(48,120,'>',mint,28,'consolab')
    label(86,120,draft or 'Ask Codex anything',white if draft else muted,26)
    if i%10 < 6 or 68 <= i <= 78:
        x = 86 + round(len(draft)*fonts['consola',26].getlength('a'))
        d.rectangle((x,106,x+2,133),mint)
    if listening:
        n = 2 + int(6*abs(sin(i*.47)*sin(i*.17)))
        for j in range(8):
            d.rounded_rectangle((39+j*10,182,44+j*10,202),2,mint if j<n else '#394459')
        label(137,192,f'00:0{(i-12)//10}  Listening (local)  ·  Esc cancel',mint)
    elif waiting:
        label(38,192,'Transcribing (local)  ·  Esc cancel',mint)
    else:
        label(38,192,'F6  Toggle dictation',muted,20)
    d.line((30,233,930,233),'#313a4b')
    step = 0 if i<12 else 1 if listening else 2 if waiting else 3
    key = 'Enter' if step==3 else 'Space'
    y = 279 if listening else 275
    d.rounded_rectangle((35,y-21,158,y+21),8,mint if listening else '#263247',outline=mint,width=2)
    label(66,y,key,'#10141e' if listening else mint,22,'consolab')
    label(184,275,['Hold Space to start','Keep holding while you speak','Release Space to transcribe','Edit the draft, then press Enter to send'][step],white,25,'segoeuib')
    for j in range(4):
        d.rounded_rectangle((812+j*30,273,833+j*30,278),2,mint if step==j else '#3c485f')
    return im

if __name__ == '__main__':
    frames = [frame(i) for i in range(98)]
    frames[0].save(root/'dictation.gif',save_all=True,append_images=frames[1:],duration=100,loop=0,optimize=True)
