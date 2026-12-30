// Shows a scene of src/space/space.fx in a browser and takes stills of it, to try out the look without Windows.
// node tools/space/look.cjs <scene 0-4> <wide>x<tall> <seconds,seconds,...> <folder>
const fs = require('fs'), path = require('path'), { chromium } = require('playwright')
const [scene, size, times, out] = process.argv.slice(2)
const [w, h] = size.split('x').map(Number), dir = path.join(__dirname, '../../src/space')
const names = ['moon', 'earth', 'jupiter', 'carina', 'milky-way']
const maps = [[['moon', 'moon-east', 'moon-north']], [['earth-day'], ['earth-night'], ['earth-clouds']], [['jupiter']], [['carina']], [['milky-way']]][scene]
const data = maps.map(m => m.map(n => 'data:image/jpeg;base64,' + fs.readFileSync(path.join(dir, n + '.jpg')).toString('base64')))
;(async () => {
  const b = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] })
  const p = await b.newPage({ viewport: { width: w, height: h } })
  p.on('console', m => console.log(m.text()))
  await p.setContent('<body style="margin:0;background:#000"><canvas></canvas>')
  await p.evaluate(async ({ data, w, h, fx, scene }) => {
    const c = document.querySelector('canvas'); c.width = w; c.height = h; c.style.display = 'block'
    const g = c.getContext('webgl2', { preserveDrawingBuffer: true }); let first
    const any = g.getExtension('EXT_texture_filter_anisotropic')
    for (let i = 0; i < data.length; i++) {
      const parts = await Promise.all(data[i].map(async s => { const m = new Image(); m.src = s; await m.decode(); const k = new OffscreenCanvas(m.width, m.height).getContext('2d'); k.drawImage(m, 0, 0); return k.getImageData(0, 0, m.width, m.height) }))
      const a = parts[0]; first ||= a
      if (parts[2]) for (let j = 0; j < a.data.length; j += 4) { a.data[j + 1] = parts[1].data[j]; a.data[j + 2] = parts[2].data[j] }
      g.activeTexture(g.TEXTURE0 + i); g.bindTexture(g.TEXTURE_2D, g.createTexture()); g.texImage2D(g.TEXTURE_2D, 0, g.RGBA, g.RGBA, g.UNSIGNED_BYTE, a); g.generateMipmap(g.TEXTURE_2D)
      g.texParameteri(g.TEXTURE_2D, g.TEXTURE_MIN_FILTER, g.LINEAR_MIPMAP_LINEAR); g.texParameteri(g.TEXTURE_2D, g.TEXTURE_WRAP_T, g.CLAMP_TO_EDGE); if (any) g.texParameterf(g.TEXTURE_2D, any.TEXTURE_MAX_ANISOTROPY_EXT, 8)
    }
    const head = `#version 300 es
precision highp float; precision highp sampler2D;
#define SCENE ${scene}
#define PICTURE ${(first.width / first.height).toFixed(6)}
#define TALL ${first.height.toFixed(1)}
#define float2 vec2
#define float3 vec3
#define float4 vec4
#define lerp mix
#define frac fract
#define atan2 atan
#define ddx dFdx
#define ddy dFdy
#define TEXG(n, uv, dx, dy) textureGrad(map##n, uv, dx, dy)
#define TEXL(n, uv, l) textureLod(map##n, uv, l)
uniform sampler2D map0, map1, map2; uniform vec2 size; uniform float now; out vec4 o;
`.replace(/map##n/g, 'MAP(n)').replace('#define TEXG', '#define MAP(n) MAPB(n)\n#define MAPB(n) map_##n\n#define TEXG')
    const plain = head.replace(/#define MAP.*\n/g, '').replace(/MAP\(n\)/g, 'maps[n]').replace('map0, map1, map2', 'maps[3]')
    const make = (k, t) => { const s = g.createShader(k); g.shaderSource(s, t); g.compileShader(s); if (!g.getShaderParameter(s, g.COMPILE_STATUS)) console.log(g.getShaderInfoLog(s)); return s }
    const r = g.createProgram(); g.attachShader(r, make(g.VERTEX_SHADER, '#version 300 es\nvoid main(){gl_Position=vec4(gl_VertexID==1?3.:-1.,gl_VertexID==2?-3.:1.,0,1);}'))
    g.attachShader(r, make(g.FRAGMENT_SHADER, plain + fx + '\nvoid main(){ o = shown(vec2(gl_FragCoord.x, size.y - gl_FragCoord.y), size, now); }')); g.linkProgram(r); g.useProgram(r)
    g.uniform1iv(g.getUniformLocation(r, 'maps'), [0, 1, 2]); g.uniform2f(g.getUniformLocation(r, 'size'), w, h); g.viewport(0, 0, w, h)
    window.at = t => { g.uniform1f(g.getUniformLocation(r, 'now'), t); g.drawArrays(g.TRIANGLES, 0, 3); g.finish(); if (g.getError()) console.log('error') }
  }, { data, w, h, fx: fs.readFileSync(path.join(dir, 'space.fx'), 'utf8'), scene: +scene })
  for (const t of times.split(',')) { await p.evaluate(t => at(t), +t); await p.screenshot({ path: path.join(out, `${names[scene]}-${size}-${t}.png`) }) }
  await b.close()
})()
