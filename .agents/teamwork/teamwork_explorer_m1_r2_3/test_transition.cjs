const { createRenderer, ref, h, BaseTransition, nextTick, onUnmounted, reactive } = require('../../../web/node_modules/@vue/runtime-core');

// Create a DOM-like test renderer
let elements = [];
let logs = [];

const nodeOps = {
  patchProp: (el, key, prev, next) => { el.props = el.props || {}; el.props[key] = next; },
  insert: (child, parent, anchor) => {
    parent.children = parent.children || [];
    const index = anchor ? parent.children.indexOf(anchor) : -1;
    if (index > -1) {
      parent.children.splice(index, 0, child);
    } else {
      parent.children.push(child);
    }
    child.parent = parent;
  },
  remove: (child) => {
    if (child.parent && child.parent.children) {
      const idx = child.parent.children.indexOf(child);
      if (idx > -1) child.parent.children.splice(idx, 1);
    }
  },
  createElement: (tag) => ({ tag, children: [] }),
  createText: (text) => ({ text }),
  createComment: (text) => ({ comment: text }),
  setText: (node, text) => { node.text = text; },
  setElementText: (node, text) => { node.text = text; },
  parentNode: (node) => node.parent,
  nextSibling: (node) => {
    if (!node.parent || !node.parent.children) return null;
    const idx = node.parent.children.indexOf(node);
    return node.parent.children[idx + 1] || null;
  }
};

const { render } = createRenderer(nodeOps);

async function runTest() {
  const streamRef = ref({ type: 'direct', url: 'https://video.mp4' });

  let leaveCalled = false;
  let childRenderCount = 0;
  let childRenderError = null;

  const ModalComponent = {
    props: ['stream'],
    setup(props) {
      return () => {
        return h(
          BaseTransition,
          {
            name: 'md3-player-modal',
            onLeave(el, done) {
              leaveCalled = true;
              logs.push('Transition onLeave called');
              // simulate 200ms animation delay before calling done()
              setTimeout(done, 200);
            }
          },
          () => {
            if (props.stream) {
              try {
                childRenderCount++;
                logs.push('Rendering inner container with stream: ' + props.stream.type);
                return h('div', { class: 'outer' }, [
                  h('span', props.stream.type),
                  h('span', props.stream.url)
                ]);
              } catch (e) {
                childRenderError = e;
                logs.push('Child render error: ' + e.message);
                return null;
              }
            } else {
              logs.push('props.stream is falsy in template slot');
              return null;
            }
          }
        );
      };
    }
  };

  const root = { tag: 'root', children: [] };
  render(h(ModalComponent, { stream: streamRef.value }), root);

  logs.push('Initial mount done. Children: ' + root.children.length);
  logs.push('Child tag: ' + (root.children[0] ? root.children[0].tag : 'none'));

  // Now set stream to null
  logs.push('Setting streamRef.value = null');
  streamRef.value = null;

  // Re-render
  render(h(ModalComponent, { stream: streamRef.value }), root);

  await nextTick();

  logs.push('After nextTick. Leave called: ' + leaveCalled);
  logs.push('Root children count during transition: ' + root.children.length);

  // Wait 250ms
  await new Promise(r => setTimeout(r, 250));
  logs.push('After 250ms delay. Root children count: ' + root.children.length);

  console.log(JSON.stringify({ logs, childRenderCount, childRenderError }, null, 2));
}

runTest().catch(console.error);
