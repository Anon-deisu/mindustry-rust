// Source: Arc/arc-core/src/arc/graphics/Mesh.java
// Source: Arc/arc-core/src/arc/graphics/gl/VertexBufferObject.java
// Source: Arc/arc-core/src/arc/graphics/gl/VertexBufferObjectWithVAO.java
// Source: Arc/arc-core/src/arc/graphics/gl/IndexBufferObject.java
use super::{Call, Context};
use ::glow::{ARRAY_BUFFER, Buffer, ELEMENT_ARRAY_BUFFER, HasContext};
use std::collections::BTreeMap;

/// Arc uses VAOs with GL30; GL20 binds a VBO and its attribute pointers
/// whenever the mesh changes. Only the former allocates a driver VAO.
#[derive(Clone, Copy, Debug)]
pub(crate) enum VertexArray {
    Native(::glow::VertexArray),
    Mesh(usize),
}

struct Attribute {
    buffer: Buffer,
    size: i32,
    data_type: u32,
    normalized: bool,
    stride: i32,
    offset: i32,
}

#[derive(Default)]
struct Layout {
    attributes: BTreeMap<u32, Attribute>,
    indices: Option<Buffer>,
}

#[derive(Default)]
pub(super) struct VertexBuffers {
    layouts: BTreeMap<usize, Layout>,
    next: usize,
    current: Option<usize>,
    array_buffer: Option<Buffer>,
}

impl Context {
    pub(crate) unsafe fn create_vertex_array(&self) -> Result<VertexArray, String> {
        if let Some(state) = &self.buffers {
            let mut state = state.borrow_mut();
            let key = state.next;
            state.next += 1;
            state.layouts.insert(key, Layout::default());
            Ok(VertexArray::Mesh(key))
        } else {
            let vao = unsafe { self.gl.create_vertex_array() };
            self.after("glGenVertexArrays", Call::Other);
            vao.map(VertexArray::Native)
        }
    }

    pub(crate) unsafe fn delete_vertex_array(&self, array: VertexArray) {
        match array {
            VertexArray::Native(vao) => {
                unsafe { self.gl.delete_vertex_array(vao) };
                self.after("glDeleteVertexArrays", Call::Other);
            }
            VertexArray::Mesh(key) => {
                let state = self.buffers.as_ref().unwrap();
                if state.borrow().current == Some(key) {
                    unsafe { self.bind_vertex_array(None) };
                }
                state.borrow_mut().layouts.remove(&key);
            }
        }
    }

    pub(crate) unsafe fn bind_vertex_array(&self, array: Option<VertexArray>) {
        let key = match array {
            Some(VertexArray::Native(vao)) => {
                unsafe { self.gl.bind_vertex_array(Some(vao)) };
                self.after("glBindVertexArray", Call::Other);
                return;
            }
            None if self.gl30() => {
                unsafe { self.gl.bind_vertex_array(None) };
                self.after("glBindVertexArray", Call::Other);
                return;
            }
            Some(VertexArray::Mesh(key)) => Some(key),
            None => None,
        };
        let mut state = self.buffers.as_ref().unwrap().borrow_mut();
        if state.current == key {
            return;
        }
        if let Some(previous) = state.current {
            for &index in state.layouts[&previous].attributes.keys() {
                unsafe { self.gl.disable_vertex_attrib_array(index) };
                self.after("glDisableVertexAttribArray", Call::Other);
            }
        }
        state.current = key;
        let mut bound = None;
        let mut indices = None;
        if let Some(key) = key {
            let layout = &state.layouts[&key];
            indices = layout.indices;
            for (&index, attribute) in &layout.attributes {
                if bound != Some(attribute.buffer) {
                    bound = Some(attribute.buffer);
                    unsafe { self.gl.bind_buffer(ARRAY_BUFFER, bound) };
                    self.after("glBindBuffer", Call::Other);
                }
                unsafe {
                    self.enable_vertex_attrib_array(index);
                    self.gl.vertex_attrib_pointer_f32(
                        index,
                        attribute.size,
                        attribute.data_type,
                        attribute.normalized,
                        attribute.stride,
                        attribute.offset,
                    );
                }
                self.after("glVertexAttribPointer", Call::Other);
            }
        }
        if bound.is_none() {
            unsafe { self.gl.bind_buffer(ARRAY_BUFFER, None) };
            self.after("glBindBuffer", Call::Other);
        }
        state.array_buffer = bound;
        unsafe { self.gl.bind_buffer(ELEMENT_ARRAY_BUFFER, indices) };
        self.after("glBindBuffer", Call::Other);
    }

    pub(crate) unsafe fn bind_buffer(&self, target: u32, buffer: Option<Buffer>) {
        if let Some(buffers) = &self.buffers {
            let mut state = buffers.borrow_mut();
            if target == ARRAY_BUFFER {
                state.array_buffer = buffer;
            } else if target == ELEMENT_ARRAY_BUFFER {
                let current = state.current.unwrap();
                state.layouts.get_mut(&current).unwrap().indices = buffer;
            }
        }
        unsafe { self.gl.bind_buffer(target, buffer) };
        self.after("glBindBuffer", Call::Other);
    }

    pub(crate) unsafe fn vertex_attrib_pointer_f32(
        &self,
        index: u32,
        size: i32,
        data_type: u32,
        normalized: bool,
        stride: i32,
        offset: i32,
    ) {
        if let Some(buffers) = &self.buffers {
            let mut state = buffers.borrow_mut();
            let current = state.current.unwrap();
            let buffer = state.array_buffer.unwrap();
            state.layouts.get_mut(&current).unwrap().attributes.insert(
                index,
                Attribute {
                    buffer,
                    size,
                    data_type,
                    normalized,
                    stride,
                    offset,
                },
            );
        }
        unsafe {
            self.gl
                .vertex_attrib_pointer_f32(index, size, data_type, normalized, stride, offset)
        };
        self.after("glVertexAttribPointer", Call::Other);
    }
}
