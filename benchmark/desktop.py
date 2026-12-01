"""Add multiregion desktops to the original corpus; run render.py into the same directory first."""
import json,sys
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
out=Path(sys.argv[1])
d=json.loads(Path(__file__).with_name("corpus.json").read_text())
screens=[
 ("editor","Editor   |   src / jobs.rs","fn enqueue(work: Job) { queue.push(work); }","Retry failed tasks with exponential backoff","recovering when background jobs fail"),
 ("site","Browser   |   Community Services","Events   Directory   Help   Settings","Register your dog and renew its municipal license","pet registration paperwork"),
 ("document","Writer   |   Research notes","Revision summary   Draft for comments","Glacier retreat exposes ancient rock beneath the ice","melting glaciers reveal buried stone"),
 ("operations","Monitor   |   Server room","INFO  health probe completed successfully","Replace the broken cooling fan before servers overheat","prevent computers getting too hot")]
for key,title,line,tail,q in screens:
 im=Image.new("RGB",(1400,1040),"#f6f6f1")
 draw=ImageDraw.Draw(im);font=ImageFont.truetype("DejaVuSans.ttf",21)
 draw.rectangle((0,0,1400,52),fill="#193128");draw.text((20,10),title,font=font,fill="white")
 draw.rectangle((0,54,195,1040),fill="#dae2d1");draw.multiline_text((10,85),"Files\n\nActivity\n\nBookmarks\n\nRecent",font=font,fill="black")
 for i in range(27):
  draw.text((222,67+32*i),f"{i+1:02d}    {line}    Review changes in the current workspace",font=font,fill="#26332b")
 draw.text((225,970),tail,font=font,fill="black")
 im.save(out/(key+".png"))
 d["documents"][key]=title+"\n"+tail
 d["queries"].append(["concept",q,[key]])
(out/"desktop.json").write_text(json.dumps(d))
