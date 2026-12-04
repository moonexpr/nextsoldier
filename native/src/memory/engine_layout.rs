//! The engine binary's interfaces a bot's sight calls (`engine::world`): `IEngineTrace` and
//! `IVEngineServer`, which `CreateInterface` hands out as GMod's `CEngineTraceServer` and
//! `CVEngineServer`. `read` finds each class's vtable by the host's type information and holds its
//! slot count to the SDK's (`ENGINE_*_SLOTS`, clang's dump in `layout/sdk2013.json`), so a build
//! that has moved them is refused at bind, not called wrong. Both ABIs alike: neither interface
//! has a destructor or an overload before the slots called, so their numbers are the same.

use crate::memory::image::Image;
use crate::memory::layout::{ENGINE_SERVER_SLOTS, ENGINE_TRACE_SLOTS};
use crate::memory::rtti::{Class, Rtti};

/// The interfaces' classes' vtables, as RVAs in the engine binary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interfaces {
    /// `CEngineTraceServer`'s, which `EngineTraceServer003` points at.
    pub trace: usize,
    /// `CVEngineServer`'s, which `VEngineServer021` points at.
    pub server: usize,
}

/// The classes' vtables in `image` (the engine binary, `file` naming it in a refusal), each held to
/// its slot count: at least the SDK's for the trace (GMod's has more after them), exactly GMod's
/// for the server.
pub fn read(rtti: &dyn Rtti, image: &Image, file: &str) -> Result<Interfaces, String> {
    let table = |class: Class, slots: usize, exactly: bool| -> Result<usize, String> {
        let name = rtti.name(class);
        let rva = rtti
            .vtables(image, class)
            .map_err(|_| format!("{name} is not in {file}"))?
            .first()
            .map(|t| t.rva)
            .ok_or_else(|| format!("{name} has no vtable"))?;
        let have = image.slots(rva).len();
        if (exactly && have != slots) || have < slots {
            return Err(format!("{name} has {have} slots, not {slots}"));
        }
        Ok(rva)
    };
    Ok(Interfaces {
        trace: table(Class::EngineTraceServer, ENGINE_TRACE_SLOTS, false)?,
        server: table(Class::VEngineServer, ENGINE_SERVER_SLOTS, true)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::abi::itanium::{
        ENGINE_CLUSTER_COUNT, ENGINE_CLUSTER_FOR_ORIGIN, ENGINE_PVS_FOR_CLUSTER,
    };
    use crate::memory::elf;
    use crate::memory::rtti::Itanium;
    use crate::memory::x86::{self, Flow, Instruction};
    use std::error::Error;

    #[test]
    fn test_read_refuses_an_image_without_the_classes_by_name() {
        let image = Image::new(0x1_0000, vec![]);
        let why = read(&Itanium, &image, "engine.so")
            .err()
            .unwrap_or_default();
        assert_eq!(why, "18CEngineTraceServer is not in engine.so");
    }

    /// The instructions of the body at `rva`, GCC's frame left out.
    fn body(image: &Image, rva: usize) -> Result<Vec<Instruction>, Box<dyn Error>> {
        let code = image.code_upto(rva, 256).ok_or("no code")?;
        let decoded = x86::decode(code, rva).ok_or("not decoded")?;
        Ok(decoded.into_iter().filter(|i| !i.is_frame()).collect())
    }

    /// Where the calls and the tail jump of a body land.
    fn calls(body: &[Instruction]) -> Vec<usize> {
        body.iter()
            .filter(|i| matches!(i.flow, Flow::Call | Flow::Jump))
            .filter_map(|i| i.target)
            .collect()
    }

    /// GMod's linux64 engine.so, when NEXTSOLDIER_ENGINE_SO names it: the classes as many slots as
    /// the binding holds them to, and each slot it calls doing what its name says, by its code.
    #[test]
    fn test_read_engine_so_the_slots_called_are_what_they_are_named() -> Result<(), Box<dyn Error>>
    {
        let Some(file) = crate::memory::image::engine_so() else {
            return Ok(());
        };
        let image = elf::parse_file(&file)?;
        let found = read(&Itanium, &image, "engine.so")?;
        assert_eq!(image.slots(found.trace).len(), 23, "the SDK's 18, GMod's 5");
        let server = image.slots(found.server);
        // GetClusterForOrigin(origin): CM_LeafCluster(CM_PointLeafnum(origin)), the origin passed
        // on; CheckOriginInPVS (13) finds the origin's cluster by the same two
        let cluster = body(&image, server[ENGINE_CLUSTER_FOR_ORIGIN])?;
        assert_eq!(cluster[0].masked, [0x48, 0x89, 0xF7], "mov rdi, rsi");
        assert_eq!(
            cluster.last().map(|i| i.flow),
            Some(Flow::Jump),
            "a tail call"
        );
        let pair = calls(&cluster);
        assert_eq!(pair.len(), 2);
        let check = image.code_upto(server[13], 256).ok_or("no code")?;
        let in_pvs = x86::decode(check, server[13]).ok_or("not decoded")?;
        assert_eq!(
            calls(&in_pvs)[..2],
            pair[..],
            "CheckOriginInPVS's first two calls"
        );
        // GetPVSForCluster(cluster, length, pvs): the bytes a PVS takes, (clusters + 7) >> 3
        let pvs = body(&image, server[ENGINE_PVS_FOR_CLUSTER])?;
        let rounds = pvs.windows(2).any(|w| {
            w[0].masked.len() == 3
                && w[0].masked[0] == 0x8D
                && w[0].masked[2] == 0x07
                && w[1].masked.len() == 3
                && w[1].masked[0] == 0xC1
                && w[1].masked[2] == 0x03
        });
        assert!(rounds, "lea r32, [rax + 7]; sar r32, 3");
        // GetClusterCount and GetAllClusterBounds (115) read the same global's clusters
        let count = body(&image, server[ENGINE_CLUSTER_COUNT])?;
        let bounds = image
            .code_upto(server[ENGINE_CLUSTER_COUNT + 1], 256)
            .ok_or("no code")?;
        let bounds = x86::decode(bounds, server[ENGINE_CLUSTER_COUNT + 1]).ok_or("not decoded")?;
        assert_eq!(count[0].target, bounds[0].target, "the same global");
        assert!(count[0].target.is_some());
        Ok(())
    }
}
