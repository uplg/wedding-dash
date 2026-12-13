import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Instruction;
import java.io.*;

public class DisasmRange extends GhidraScript {
    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        long start = Long.parseUnsignedLong(args[0], 16);
        long end = Long.parseUnsignedLong(args[1], 16);
        PrintWriter out = new PrintWriter(new BufferedWriter(new FileWriter(args[2])));
        disassemble(toAddr(start));
        Address a = toAddr(start);
        Address e = toAddr(end);
        while (a.compareTo(e) < 0) {
            Instruction ins = getInstructionAt(a);
            if (ins == null) { a = a.add(1); continue; }
            out.println(ins.getAddress() + "  " + ins.toString());
            a = ins.getMaxAddress().add(1);
        }
        out.close();
        println("DISDONE");
    }
}
