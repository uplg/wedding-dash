import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.program.model.listing.Function;
import java.io.*;
import java.nio.file.*;
import java.util.*;

public class DecompileBatch extends GhidraScript {
    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length < 2) { println("usage: DecompileBatch addrfile outfile"); return; }
        List<String> lines = Files.readAllLines(Paths.get(args[0]));
        DecompInterface ifc = new DecompInterface();
        ifc.openProgram(currentProgram);
        PrintWriter out = new PrintWriter(new BufferedWriter(new FileWriter(args[1])));
        Set<String> seen = new HashSet<>();
        for (String line : lines) {
            line = line.trim();
            if (line.isEmpty() || line.startsWith("#")) continue;
            // format: hexaddr [optional label...]
            String[] parts = line.split("\\s+", 2);
            long t;
            try { t = Long.parseUnsignedLong(parts[0].startsWith("0x")||parts[0].startsWith("0X") ? parts[0].substring(2) : parts[0], 16); }
            catch (Exception e) { println("BADADDR " + line); continue; }
            Function f = getFunctionContaining(toAddr(t));
            if (f == null) { println("NOFUNC " + parts[0]); continue; }
            String key = f.getEntryPoint().toString();
            if (!seen.add(key)) continue;
            String label = parts.length>1 ? " // " + parts[1] : "";
            out.println("\n===== " + f.getName() + " @ " + f.getEntryPoint() + " size=" + f.getBody().getNumAddresses() + label + " =====");
            DecompileResults res = ifc.decompileFunction(f, 120, monitor);
            if (res != null && res.getDecompiledFunction() != null) out.println(res.getDecompiledFunction().getC());
            else out.println("// decompile failed");
            out.flush();
            println("DECOMP " + key + " " + f.getName());
        }
        out.close();
        println("BATCHDONE seen=" + seen.size());
    }
}
