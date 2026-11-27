const BINARY_BY_ARCH = {
  arm: 'index.linux-arm-gnueabihf.node',
  arm64: 'index.linux-arm64-gnu.node',
}

const binary = BINARY_BY_ARCH[process.arch]
if (process.platform !== 'linux' || !binary) {
  throw new Error(`ferrio: unsupported platform ${process.platform}-${process.arch}`)
}

module.exports = require(`./${binary}`)