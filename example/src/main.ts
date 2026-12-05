import {Pin, PinBias, PinMode, ReadEdge} from 'ferrio'

const inputPin = 5 // GPIO 5
const outPin = 6 // GPIO 5


// creating pin interfaces
const input = new Pin({
    pinNumber: inputPin,
    mode: PinMode.Input,
    readEdge: ReadEdge.Both,
    debouncePeriod: 1,
    bias: PinBias.PullDown
})
const out = new Pin({pinNumber: outPin, mode: PinMode.Output})


const readLoop = async () => {
    try {
        // wait for the front change, non-blocking promise
        const value = await input.readEdge(10000);

        // write value to the out pin
        out.write(!!value)

        console.log("Pin value = ", value)
        setImmediate(readLoop)
    } catch (e) {
        console.error("There is an error during read: ", e)
    }
}

console.log("Starting listening for changes....")

// start reading values
void readLoop()
process.on('SIGINT', () => {
    // destroy interface on exit
    input.close()
    process.exit(0)
})
