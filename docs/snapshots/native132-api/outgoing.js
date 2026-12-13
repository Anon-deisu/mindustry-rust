(()=>{
const s=globalThis.__native132Outgoing,c=s.connections[0];
Call.menu(13201,'B','M',[['a',null],['b']]);
Call.followUpMenu(13202,null,'f',[['x']]);
Call.hideFollowUpMenu(13202);
Call.textInput(13203,'T',null,8,'d',true);
Call.textInput(13204,null,'q',9,null,false,true);
Call.menu(c,13211,'U','N',[['c',null],['d']]);
Call.followUpMenu(c,13212,null,'g',[['y']]);
Call.hideFollowUpMenu(c,13212);
Call.textInput(c,13213,'V',null,10,'e',false);
Call.textInput(c,13214,null,'r',11,null,true,false);
return JSON.stringify({sent:true,packetCount:10,targetHasConnected:c.hasConnected,capturedConnections:s.connections.length,packetIdentity:s.packetIdentity});
})()
