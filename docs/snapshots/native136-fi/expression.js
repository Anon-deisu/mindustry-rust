(() => {
  const base = new Fi('D:/MDT/mindustryrust/target/verification/native136-fi/profile/fi-scope136');
  if (base.exists()) throw new Error('native136 Fi fixture already exists; do not overwrite it');
  const src = base.child('src'), sub = src.child('nested'), dst = base.child('copied');
  const a = src.child('a.txt'), b = src.child('b.bin'), c = sub.child('c.txt');
  sub.mkdirs();
  a.writeString('alpha136', false);
  b.writeString('beta136', false);
  c.writeString('gamma136', false);
  const checks = {}, observed = {};
  const paths = values => values.map(f => f.path());
  const seqValues = seq => { const values = []; for (let i = 0; i < seq.size; i++) values.push(seq.get(i)); return values; };
  const equal = (left, right) => JSON.stringify(left) === JSON.stringify(right);
  const children = src.list();
  const expected = [];
  for (const child of children) {
    if (child.isDirectory()) expected.push(...paths(child.list()));
    else expected.push(child.path());
  }
  const walked = [];
  let nestedReads = 0, leafIdentity = false;
  a.walk(f => { leafIdentity = f === a; });
  src.walk(f => {
    walked.push(f.path());
    if (f.readString().endsWith('136') && src.exists()) nestedReads++;
  });
  checks.walk = leafIdentity && equal(walked, expected) && nestedReads === 3;
  const all = src.findAll(), retained = [];
  const selected = src.findAll(f => { if (f.name().endsWith('.txt')) { retained.push(f); return true; } return false; });
  checks.findAll = all.size === 3 && equal(paths(seqValues(all)), expected) && selected.size === 2 &&
    seqValues(selected).every((f, i) => f === retained[i]);
  const immediate = src.seq(), alias = immediate, originalFirst = immediate.get(0);
  const cursor = immediate.iterator();
  const firstFromCursor = cursor.next();
  cursor.remove();
  checks.seq = getRealClass(immediate).name === 'arc.struct.Seq' && firstFromCursor === originalFirst &&
    alias.size === children.length - 1 && equal(paths(seqValues(immediate)), paths(children).slice(1));
  const suffix = src.list('.txt'), fileArguments = [];
  const files = src.list(new FileFilter(file => {
    fileArguments.push(file);
    return file.getName().endsWith('.txt');
  }));
  let firstParent = null, parentStable = true;
  const nameArguments = [];
  const named = src.list(new FilenameFilter((directory, name) => {
    if (firstParent === null) firstParent = directory;
    parentStable = parentStable && directory === firstParent && directory.isDirectory();
    nameArguments.push(name);
    return name.endsWith('.txt');
  }));
  src.list(new FilenameFilter((directory, name) => { parentStable = parentStable && directory === firstParent; return false; }));
  checks.filters = equal(paths(suffix), [a.path()]) && equal(paths(files), paths(suffix)) && equal(paths(named), paths(suffix)) &&
    equal(fileArguments.map(file => file.getName()), children.map(f => f.name())) &&
    fileArguments.every(file => getRealClass(file).name === 'java.io.File') &&
    getRealClass(firstParent).name === 'java.io.File' && parentStable && equal(nameArguments, children.map(f => f.name()));
  const sentinel = new Error('native136-original-callback');
  let visitsBeforeThrow = 0, originalException = false;
  try { src.walk(f => { visitsBeforeThrow++; throw sentinel; }); }
  catch (failure) { originalException = failure === sentinel; }
  checks.callbackException = visitsBeforeThrow === 1 && originalException;
  src.copyFilesTo(dst);
  checks.copyFilesTo = dst.child('a.txt').readString() === 'alpha136' && dst.child('b.bin').readString() === 'beta136' &&
    dst.child('nested').child('c.txt').readString() === 'gamma136' && !dst.child('src').exists();
  observed.walkOrder = walked;
  observed.selected = paths(seqValues(selected));
  observed.parentPath = firstParent.getPath();
  const owned = [a, b, c, sub, src, dst.child('a.txt'), dst.child('b.bin'), dst.child('nested').child('c.txt'), dst.child('nested'), dst, base];
  const deleted = owned.map(file => file.delete());
  checks.cleanup = deleted.every(Boolean) && !base.exists();
  return JSON.stringify({checks, observed});
})()
