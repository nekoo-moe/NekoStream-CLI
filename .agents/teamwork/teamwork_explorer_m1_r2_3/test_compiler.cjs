const { compile } = require('../../../web/node_modules/@vue/compiler-dom');

const template = `
<Transition name="md3-player-modal">
  <div v-if="stream" class="modal">
    <div v-if="stream.type !== 'iframe'" class="direct">Direct</div>
    <iframe v-else :key="stream.url" :src="stream.url" />
  </div>
</Transition>
`;

const res = compile(template, { mode: 'module' });
console.log(res.code);
