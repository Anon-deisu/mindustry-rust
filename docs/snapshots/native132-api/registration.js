(()=>{
const s=globalThis.__native132Outgoing={connections:[],packetIdentity:[]};
Events.on(EventType.ConnectionEvent,e=>s.connections.push(e.connection));
Events.on(EventType.ConnectPacketEvent,e=>s.packetIdentity.push(s.connections.some(c=>c===e.connection)));
return JSON.stringify({ready:true});
})()
