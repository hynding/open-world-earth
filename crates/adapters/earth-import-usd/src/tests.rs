use super::*;
use openusd::{usda, usdc, usdz};
use ow_conformance::check_import;
use ow_math::{DVec3, Vec3};
use ow_null::{MemorySource, NullCodec};
use ow_port_codec::{CodecError, DataFormat, Value};
use ow_port_models::{ModelData, ModelLimits};
use ow_port_render::{TextureData, TextureFormat};
use std::collections::BTreeMap;
use std::io::Cursor;

/// Reads a "picture" of four bytes as one dot of that colour.
struct OneDot;

impl CodecPort for OneDot {
    fn data_formats(&self) -> Vec<DataFormat> {
        NullCodec.data_formats()
    }

    fn decode_data(&self, format: DataFormat, bytes: &[u8]) -> Result<Value, CodecError> {
        NullCodec.decode_data(format, bytes)
    }

    fn encode_data(&self, format: DataFormat, value: &Value) -> Result<Vec<u8>, CodecError> {
        NullCodec.encode_data(format, value)
    }

    fn decode_image(&self, bytes: &[u8], _max_size: u32) -> Result<TextureData, CodecError> {
        if bytes.len() != 4 {
            return Err(CodecError::Malformed {
                line: 1,
                message: "no dot".to_owned(),
            });
        }
        Ok(TextureData {
            width: 1,
            height: 1,
            format: TextureFormat::Rgba8Srgb,
            pixels: bytes.to_vec(),
            repeat: false,
        })
    }
}

fn port() -> UsdScenes {
    UsdScenes::new(Arc::new(OneDot))
}

fn ask() -> ImportAsk {
    ImportAsk {
        limits: ModelLimits {
            max_vertices: 20_000,
            max_texture_size: 64,
            max_textures: 4,
            max_materials: 8,
            max_nodes: 64,
            blocks: None,
        },
        ..ImportAsk::default()
    }
}

/// A scene in centimetres with Z up: a hut of a mesh with a red door, turned
/// and moved; a ball, a hidden thing, and a chair in a file of its own.
const HUT: &str = r#"#usda 1.0
(
    defaultPrim = "Hut"
    metersPerUnit = 0.01
    upAxis = "Z"
)

def Xform "Hut"
{
    double3 xformOp:translate = (100, 200, 0)
    float xformOp:rotateZ = 90
    uniform token[] xformOpOrder = ["xformOp:translate", "xformOp:rotateZ"]

    def Mesh "Walls" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {
        uniform token subdivisionScheme = "none"
        point3f[] points = [(0, 0, 0), (400, 0, 0), (400, 300, 0), (0, 300, 0), (0, 0, 250), (400, 0, 250), (400, 300, 250), (0, 300, 250)]
        int[] faceVertexCounts = [4, 4, 4, 4, 4, 4]
        int[] faceVertexIndices = [0, 3, 2, 1, 4, 5, 6, 7, 0, 1, 5, 4, 1, 2, 6, 5, 2, 3, 7, 6, 3, 0, 4, 7]
        texCoord2f[] primvars:st = [(0, 0), (1, 0), (1, 1), (0, 1)] (
            interpolation = "faceVarying"
        )
        int[] primvars:st:indices = [0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3]
        rel material:binding = </Hut/Looks/Plaster>

        def GeomSubset "Door" (
            prepend apiSchemas = ["MaterialBindingAPI"]
        )
        {
            uniform token elementType = "face"
            uniform token familyName = "materialBind"
            int[] indices = [2]
            rel material:binding = </Hut/Looks/Red>
        }
    }

    def Sphere "Knob"
    {
        double radius = 10
        color3f[] primvars:displayColor = [(0, 0, 1)]
        double3 xformOp:translate = (200, 0, 125)
        uniform token[] xformOpOrder = ["xformOp:translate"]
    }

    def Cube "Hidden"
    {
        double size = 9000
        token visibility = "invisible"
    }

    def "Chair" (
        prepend references = @./parts/chair.usda@
    )
    {
    }

    def PointInstancer "Grass"
    {
    }

    def Scope "Looks"
    {
        def Material "Plaster"
        {
            token outputs:surface.connect = </Hut/Looks/Plaster/Surface.outputs:surface>

            def Shader "Surface"
            {
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor.connect = </Hut/Looks/Plaster/Picture.outputs:rgb>
                float inputs:roughness = 0.9
                token outputs:surface
            }

            def Shader "Picture"
            {
                uniform token info:id = "UsdUVTexture"
                asset inputs:file = @./plaster.png@
                float3 outputs:rgb
            }
        }

        def Material "Red"
        {
            token outputs:surface.connect = </Hut/Looks/Red/Surface.outputs:surface>

            def Shader "Surface"
            {
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = (1, 0, 0)
                float inputs:metallic = 0.25
                float inputs:opacity = 0.5
                token outputs:surface
            }
        }
    }
}
"#;

const CHAIR: &str = r#"#usda 1.0
(
    defaultPrim = "Chair"
)

def Xform "Chair"
{
    def Cube "Seat"
    {
        double size = 50
        double3 xformOp:translate = (1000, 0, 25)
        uniform token[] xformOpOrder = ["xformOp:translate"]
    }
}
"#;

fn scene() -> BTreeMap<String, Vec<u8>> {
    [
        ("hut.usda", HUT.as_bytes()),
        ("parts/chair.usda", CHAIR.as_bytes()),
        ("plaster.png", &[200, 190, 180, 255]),
    ]
    .map(|(name, bytes)| (name.to_owned(), bytes.to_vec()))
    .into()
}

fn import(files: &BTreeMap<String, Vec<u8>>, name: &str) -> Result<Imported, ModelError> {
    port().import(&MemorySource(files.clone()), name, &ask())
}

/// Where the corners of a thing are, lowest and highest.
fn ends(model: &ModelData, name: &str) -> (DVec3, DVec3) {
    let node = model.nodes.iter().find(|it| it.name == name).unwrap();
    let many = DVec3::splat(f64::INFINITY);
    let corners = node.primitives.iter().flat_map(|it| &it.mesh.positions);
    corners
        .map(|it| node.local_transform.translation + Vec3::from_array(*it).as_dvec3())
        .fold((many, -many), |(low, high), at| (low.min(at), high.max(at)))
}

fn near(a: DVec3, b: DVec3) {
    assert!((a - b).length() < 1e-3, "{a:?} is not {b:?}");
}

fn faces_look_out(model: &ModelData) {
    for piece in model.nodes.iter().flat_map(|it| &it.primitives) {
        let mesh = &piece.mesh;
        for triangle in mesh.indices.chunks(3) {
            let at = |it: usize| Vec3::from_array(mesh.positions[triangle[it] as usize]);
            let way = (at(1) - at(0)).cross(at(2) - at(0));
            let normal = Vec3::from_array(mesh.normals[triangle[0] as usize]);
            assert!(way.dot(normal) >= 0.0);
        }
    }
}

fn is_the_hut(made: &Imported) {
    let model = &made.model;
    // Turned a quarter, 4 m along X became 4 m along Y there, which is -Z here.
    let (low, high) = ends(model, "Walls");
    near(low, DVec3::new(-2.0, 0.0, -6.0));
    near(high, DVec3::new(1.0, 2.5, -2.0));
    let (low, high) = ends(model, "Knob");
    near((low + high) * 0.5, DVec3::new(1.0, 1.25, -4.0));
    let (low, high) = ends(model, "Seat");
    near((low + high) * 0.5, DVec3::new(1.0, 0.25, -12.0));
    assert!(model.nodes.iter().all(|it| it.name != "Hidden"));
    assert!(made.notes.iter().any(|it| it.contains("PointInstancer")));
    faces_look_out(model);

    let walls = model.nodes.iter().find(|it| it.name == "Walls").unwrap();
    let [door, rest] = walls.primitives.as_slice() else {
        panic!("{} pieces", walls.primitives.len());
    };
    assert_eq!((door.mesh.indices.len(), rest.mesh.indices.len()), (6, 30));
    let red = &model.materials[door.material.unwrap()];
    assert_eq!(red.desc.base_color, [1.0, 0.0, 0.0, 0.5]);
    assert!(red.desc.alpha_blend && red.desc.metallic == 0.25);
    let plaster = &model.materials[rest.material.unwrap()];
    assert_eq!(plaster.desc.roughness, 0.9);
    let picture = &model.textures[plaster.base_color_texture.unwrap()];
    assert_eq!(picture.pixels, [200, 190, 180, 255]);
    // Seen in the order of pictures here, V runs down.
    assert!(
        rest.mesh
            .uvs
            .iter()
            .all(|it| it.iter().all(|it| (0.0..=1.0).contains(it)))
    );
}

#[test]
fn a_scene_of_several_files_comes_together() {
    let made = import(&scene(), "hut.usda").unwrap();
    is_the_hut(&made);
}

#[test]
fn binary_scenes_and_packages_are_the_same() {
    let binary = |text: &str| {
        let mut out = Cursor::new(Vec::new());
        usdc::CrateWriter::write(&usda::parse(text).unwrap(), &mut out).unwrap();
        out.into_inner()
    };
    let mut files = scene();
    files.insert("hut.usdc".to_owned(), binary(HUT));
    is_the_hut(&import(&files, "hut.usdc").unwrap());

    let mut package = usdz::ArchiveWriter::new(Cursor::new(Vec::new()));
    package.add_layer("hut.usdc", &binary(HUT)).unwrap();
    for name in ["parts/chair.usda", "plaster.png"] {
        package.add_layer(name, &files[name]).unwrap();
    }
    let package = package.finish().unwrap().into_inner();
    let files = BTreeMap::from([("hut.usdz".to_owned(), package)]);
    is_the_hut(&import(&files, "hut.usdz").unwrap());
}

#[test]
fn what_is_not_there_is_said() {
    let mut files = scene();
    files.remove("parts/chair.usda");
    files.remove("plaster.png");
    let made = import(&files, "hut.usda").unwrap();
    for lost in ["parts/chair.usda", "plaster.png"] {
        assert!(
            made.notes.iter().any(|it| it.contains(lost)),
            "{:?}",
            made.notes
        );
    }
}

#[test]
fn scenes_lead_out_of_no_folder() {
    struct Watching(MemorySource);
    impl SourceFiles for Watching {
        fn size(&self, name: &str) -> Result<u64, ow_port_import::SourceError> {
            assert!(!name.contains("..") && !name.starts_with('/'), "{name}");
            self.0.size(name)
        }
        fn read(
            &self,
            name: &str,
            from: u64,
            most: usize,
        ) -> Result<Vec<u8>, ow_port_import::SourceError> {
            self.0.read(name, from, most)
        }
    }
    for address in [
        "../../secret.usda",
        "/etc/passwd",
        "https://example.com/a.usd",
        "hut.usda",
    ] {
        let text = HUT.replace("./parts/chair.usda", address);
        let files = BTreeMap::from([("hut.usda".to_owned(), text.into_bytes())]);
        let _ = port().import(&Watching(MemorySource(files)), "hut.usda", &ask());
    }
}

#[test]
fn spoiled_scenes_do_no_harm() {
    check_import(&port(), "hut.usda", &scene())
        .into_result()
        .unwrap();
}

#[test]
fn spoiled_binary_scenes_do_no_harm() {
    let mut out = Cursor::new(Vec::new());
    usdc::CrateWriter::write(&usda::parse(HUT).unwrap(), &mut out).unwrap();
    let files = BTreeMap::from([("hut.usdc".to_owned(), out.into_inner())]);
    check_import(&port(), "hut.usdc", &files)
        .into_result()
        .unwrap();
}
