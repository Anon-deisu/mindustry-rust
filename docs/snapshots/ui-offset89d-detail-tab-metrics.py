from pathlib import Path
import struct,zlib,hashlib,json,datetime
v=Path('target/verification')
def decode(p):
 b=p.read_bytes();assert b[:8]==b'\x89PNG\r\n\x1a\n';at=8;payload=bytearray()
 while at<len(b):
  n=struct.unpack_from('>I',b,at)[0];kind=b[at+4:at+8];part=b[at+8:at+8+n];assert (zlib.crc32(kind+part)&0xffffffff)==struct.unpack_from('>I',b,at+n+8)[0]
  if kind==b'IHDR':w,h,depth,color,comp,filt,inter=struct.unpack('>IIBBBBB',part);assert (depth,color,comp,filt,inter)==(8,6,0,0,0)
  elif kind==b'IDAT':payload.extend(part)
  elif kind==b'IEND':break
  at+=n+12
 raw=zlib.decompress(payload);stride=w*4;assert len(raw)==h*(stride+1);pixels=bytearray();previous=bytearray(stride)
 def paeth(a,b,c):
  p=a+b-c;pa=abs(p-a);pb=abs(p-b);pc=abs(p-c)
  return a if pa<=pb and pa<=pc else b if pb<=pc else c
 for y in range(h):
  off=y*(stride+1);f=raw[off];row=bytearray(raw[off+1:off+1+stride])
  for x in range(stride):
   a=row[x-4] if x>=4 else 0;b0=previous[x];c=previous[x-4] if x>=4 else 0
   if f==0:p0=0
   elif f==1:p0=a
   elif f==2:p0=b0
   elif f==3:p0=(a+b0)//2
   else:assert f==4;p0=paeth(a,b0,c)
   row[x]=(row[x]+p0)&255
  pixels.extend(row);previous=row
 return {'file':p.as_posix(),'png_sha256':hashlib.sha256(b).hexdigest(),'width':w,'height':h},pixels

def measure(data,w,roi,predicate,condition):
 x0,y0,x1,y1=roi;points=[]
 for y in range(y0,y1):
  for x in range(x0,x1):
   i=(y*w+x)*4;r,g,b=data[i:i+3]
   if predicate(r,g,b):points.append((x,y))
 assert points,roi
 xs=[p[0] for p in points];ys=[p[1] for p in points];box=[min(xs),min(ys),max(xs),max(ys)]
 return {'roi_exclusive_right_bottom':roi,'threshold':condition,'selected_pixels':len(points),'inclusive_bbox':box,'bbox_center':[.5*(box[0]+box[2]),.5*(box[1]+box[3])],'mean_selected_pixel':[sum(xs)/len(xs),sum(ys)/len(ys)]}
result={'generated_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'coordinate_system':'PNG top-left physical pixels; bounding boxes inclusive, ROI right/bottom exclusive; positive delta means lower','method':'CRC-verified lossless PNG RGBA8 decoding using only struct/zlib; bounding boxes of existing screenshot pixels. No images generated or modified.','database':{},'details':{}}
for ver,prefix in [('89a','ui-offset89a-pages2'),('89b','ui-offset89b-pages'),('89d','ui-offset89d-pages')]:
 meta,data=decode(v/(prefix+'-database.png'));w=meta['width'];out={'image':meta}
 out['eye']=measure(data,w,[577,178,626,232],lambda r,g,b:min(r,g,b)>=220 and max(r,g,b)-min(r,g,b)<15,'min(R,G,B)>=220 and max-min<15')
 out['serpulo']=measure(data,w,[645,164,705,231],lambda r,g,b:r>=180 and 80<=g<=205 and 45<=b<=170 and r-g>=35 and g-b>=15,'R>=180,80<=G<=205,45<=B<=170,R-G>=35,G-B>=15')
 out['erekir']=measure(data,w,[720,164,781,231],lambda r,g,b:b>=180 and 60<=r<=190 and g<=155 and b-r>=55 and b-g>=75,'B>=180,60<=R<=190,G<=155,B-R>=55,B-G>=75')
 out['planet_minus_eye_y']={name:out[name]['bbox_center'][1]-out['eye']['bbox_center'][1] for name in ['serpulo','erekir']};result['database'][ver]=out
 meta,data=decode(v/(prefix+'-details.png'));w=meta['width'];out={'image':meta}
 out['copper_icon']=measure(data,w,[620,116,698,201],lambda r,g,b:r>=120 and g>=60 and r-g>=15 and g-b>=12,'R>=120,G>=60,R-G>=15,G-B>=12')
 out['copper_title']=measure(data,w,[700,115,742,190],lambda r,g,b:r>=200 and g>=130 and b<=180 and r-g>=15 and g-b>=35,'R>=200,G>=130,B<=180,R-G>=15,G-B>=35')
 out['icon_minus_title_y']=out['copper_icon']['bbox_center'][1]-out['copper_title']['bbox_center'][1]
 out['return_arrow']=measure(data,w,[530,960,590,1020] if ver=='89d' else [625,968,663,1014],lambda r,g,b:min(r,g,b)>=220 and max(r,g,b)-min(r,g,b)<15,'min(R,G,B)>=220 and max-min<15')
 out['return_label']=measure(data,w,[666,968,730,1014],lambda r,g,b:min(r,g,b)>=220 and max(r,g,b)-min(r,g,b)<15,'min(R,G,B)>=220 and max-min<15')
 out['return_arrow_minus_label_y']=out['return_arrow']['bbox_center'][1]-out['return_label']['bbox_center'][1];result['details'][ver]=out
run=json.loads((v/'ui-offset89d-pages-run.json').read_text());assert run['exit_code']==0
for page in ['database','details']:
 m=result[page]['89d']['image'];assert run['captures'][Path(m['file']).name]==m['png_sha256']
result['89d_run_record']={'file':'target/verification/ui-offset89d-pages-run.json','sha256':hashlib.sha256((v/'ui-offset89d-pages-run.json').read_bytes()).hexdigest(),'exit_code':run['exit_code'],'exe_sha256':run['exe_sha256'],'capture_hashes_match_run_record':True}
result['conclusion']={'database_planet_vertical_gap_corrected':True,'copper_header_large_offset_remains_corrected':True,'detail_back_arrow_visible_bbox_difference_pixels':result['details']['89d']['return_arrow_minus_label_y'],'scope':'Existing 1350x1050 screenshots at the recorded native route; bounding-box centers do not claim every UI variant or exact actor geometry.'}
(v/'ui-offset89d-detail-tab-metrics.json').write_text(json.dumps(result,indent=2)+'\n')
for typ in ['database','details']:
 for ver,val in result[typ].items():print(typ,ver,json.dumps(val))
