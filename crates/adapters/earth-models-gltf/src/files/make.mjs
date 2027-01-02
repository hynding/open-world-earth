// Makes the small files the tests of this crate and of earth-codec-image read.
// They are kept beside this script, so it is needed only to change them.
//
//   npm install ktx2-encoder @gltf-transform/core @gltf-transform/extensions \
//       @gltf-transform/functions meshoptimizer draco3dgltf
//   node make.mjs MODELS PICTURES
//
// The picture grows redder to the right and greener downwards. The mesh is a
// hill of 9 by 9 corners, 2 m wide and 0.5 m high, in the plane of x and z.
import { Document, NodeIO } from '@gltf-transform/core';
import { ALL_EXTENSIONS, KHRTextureBasisu } from '@gltf-transform/extensions';
import { draco, meshopt, quantize, reorder } from '@gltf-transform/functions';
import { MeshoptDecoder, MeshoptEncoder } from 'meshoptimizer';
import draco3d from 'draco3dgltf';
import { encodeToKTX2 } from 'ktx2-encoder';
import { writeFileSync } from 'node:fs';

const [models, pictures] = process.argv.slice(2);

async function picture(width, height, alpha, isUASTC, generateMipmap) {
    const data = new Uint8Array(width * height * 4);
    for (let y = 0; y < height; y++) {
        for (let x = 0; x < width; x++) {
            data.set([(x * 255) / (width - 1), (y * 255) / (height - 1), 60,
                alpha ? (x < width / 2 ? 0 : 255) : 255], (y * width + x) * 4);
        }
    }
    return encodeToKTX2(data, {
        isUASTC, generateMipmap, needSupercompression: isUASTC, qualityLevel: 255,
        imageDecoder: async () => ({ data, width, height }),
    });
}

writeFileSync(`${pictures}/etc1s.ktx2`, await picture(32, 16, false, false, true));
writeFileSync(`${pictures}/uastc.ktx2`, await picture(32, 16, false, true, true));
writeFileSync(`${pictures}/alpha.ktx2`, await picture(32, 16, true, true, true));
writeFileSync(`${pictures}/alone.ktx2`, await picture(30, 18, false, false, false));

await MeshoptEncoder.ready;
await MeshoptDecoder.ready;
const io = new NodeIO().registerExtensions(ALL_EXTENSIONS).registerDependencies({
    'meshopt.encoder': MeshoptEncoder,
    'meshopt.decoder': MeshoptDecoder,
    'draco3d.encoder': await draco3d.createEncoderModule(),
    'draco3d.decoder': await draco3d.createDecoderModule(),
});

function hill() {
    const document = new Document();
    const buffer = document.createBuffer();
    const [places, normals, uvs, colors, corners] = [[], [], [], [], []];
    for (let j = 0; j < 9; j++) {
        for (let i = 0; i < 9; i++) {
            const [x, z] = [i / 4 - 1, j / 4 - 1];
            const far = Math.hypot(x, z);
            const slope = far < 1 ? Math.sin(far * Math.PI) * Math.PI / 4 : 0;
            const long = Math.hypot(1, slope);
            places.push(x, far < 1 ? 0.25 + 0.25 * Math.cos(far * Math.PI) : 0, z);
            normals.push(far ? x / far * slope / long : 0, 1 / long, far ? z / far * slope / long : 0);
            uvs.push(i / 8, j / 8);
            colors.push(i / 8, j / 8, 0.5, 1);
            if (i < 8 && j < 8) {
                const at = j * 9 + i;
                corners.push(at, at + 9, at + 1, at + 1, at + 9, at + 10);
            }
        }
    }
    const numbers = (type, array) => document.createAccessor().setBuffer(buffer).setType(type).setArray(array);
    const mesh = document.createPrimitive()
        .setAttribute('POSITION', numbers('VEC3', new Float32Array(places)))
        .setAttribute('NORMAL', numbers('VEC3', new Float32Array(normals)))
        .setAttribute('TEXCOORD_0', numbers('VEC2', new Float32Array(uvs)))
        .setAttribute('COLOR_0', numbers('VEC4', new Float32Array(colors)))
        .setIndices(numbers('SCALAR', new Uint16Array(corners)))
        .setMaterial(document.createMaterial('grass').setRoughnessFactor(0.9));
    const node = document.createNode('hill').setMesh(document.createMesh('hill').addPrimitive(mesh));
    document.createScene().addChild(node);
    return document;
}

const write = async (name, document) => writeFileSync(`${models}/${name}.glb`, await io.writeBinary(document));
await write('plain', hill());
const small = hill();
await small.transform(quantize());
await write('quantized', small);
for (const level of ['medium', 'high']) {
    const packed = hill();
    await packed.transform(meshopt({ encoder: MeshoptEncoder, level }));
    await write(`meshopt-${level}`, packed);
}
for (const method of ['edgebreaker', 'sequential']) {
    const packed = hill();
    await packed.transform(draco({ method }));
    await write(`draco-${method}`, packed);
}
const pictured = hill();
pictured.createExtension(KHRTextureBasisu).setRequired(true);
pictured.getRoot().listMaterials()[0].setBaseColorTexture(
    pictured.createTexture('ramp').setMimeType('image/ktx2').setImage(await picture(32, 16, false, false, true)));
await write('basisu', pictured);
