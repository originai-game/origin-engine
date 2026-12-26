"""Scratch only: dump a lip fluid's header, particles and secondaries.

Never committed. OG_FLUID_DUMP=<dir> writes <key>-<clock>.bin every
OG_FLUID_DUMP_EVERY ticks: three u32 word counts, then the three buffers.
Undo with `git checkout -- crates/og-render/src/systems/fluids/visual_fluid.rs`
(the file has no other local change).
"""
import pathlib
import sys

path = pathlib.Path(sys.argv[1]) / "crates/og-render/src/systems/fluids/visual_fluid.rs"
s = path.read_text()


def swap(old, new, count=1):
    global s
    assert s.count(old) == count, (s.count(old), old)
    s = s.replace(old, new)


swap(
    """                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        )
    };
    Sim {""",
    """                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            },
        )
    };
    Sim {""",
)
swap(
    "                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX,\n",
    "                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_SRC,\n",
)
swap(
    """            run(8, particles);
        }
    }
}
""",
    """            run(8, particles);
        }
        drop(pass);
        let Ok(dir) = std::env::var("OG_FLUID_DUMP") else { return };
        let every: u32 = std::env::var("OG_FLUID_DUMP_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(6);
        for job in &self.jobs {
            let sim = &self.sims[&job.key];
            let clock = sim.emission.ticks;
            if sim.shape.lip.is_none() || job.plan.steps == 0 || clock % every != 0 {
                continue;
            }
            let parts = [&sim.head, &sim.particles, &sim.secondary];
            let sizes = parts.map(|b| b.size());
            let read = sim.dump_buffer.clone();
            let mut at = 0;
            for (b, size) in parts.into_iter().zip(sizes) {
                encoder.copy_buffer_to_buffer(b, 0, &read, at, size);
                at += size;
            }
            let mapped = read.clone();
            let file = format!("{dir}/{:016x}-{clock:05}.bin", job.key);
            encoder.map_buffer_on_submit(&read, wgpu::MapMode::Read, .., move |result| {
                if result.is_ok() && let Ok(data) = mapped.slice(..).get_mapped_range() {
                    let mut out: Vec<u8> = sizes.iter().flat_map(|s| ((s / 4) as u32).to_le_bytes()).collect();
                    out.extend_from_slice(&data);
                    std::fs::write(&file, out).expect("fluid dump");
                    drop(data);
                    mapped.unmap();
                }
            });
        }
    }
}
""",
)
# encode has no device, so the readback buffer is made with the simulation.
swap(
    "        group: Default::default(),\n        last: None,\n",
    """        dump_buffer: crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("fluid dump"),
                size: h::LEN as u64 * 4
                    + u64::from(grid.n) * CONTACT_LAYOUT.array_stride
                    + u64::from(secondary_count(f.lip.is_some(), grid.n).max(1)) * SECONDARY_STRIDE,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            },
        ),
        group: Default::default(),
        last: None,
""",
)
start = s.index("struct Sim {")
s = s[: start + len("struct Sim {")] + "\n    dump_buffer: wgpu::Buffer," + s[start + len("struct Sim {") :]
path.write_text(s)
