const pad2 = (n) => String(n).padStart(2, '0'),
  nowStamp = (d = new Date()) =>
    String(d.getUTCFullYear()) +
    pad2(d.getUTCMonth() + 1) +
    pad2(d.getUTCDate()) +
    '-' +
    pad2(d.getUTCHours()) +
    pad2(d.getUTCMinutes()) +
    pad2(d.getUTCSeconds())

export default nowStamp
