import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;
import ghidra.program.model.listing.Data;
import ghidra.program.model.listing.DataIterator;
import java.io.*;

public class DumpIndex extends GhidraScript {
    @Override public void run() throws Exception {
        String[] args = getScriptArgs();
        String dir = args.length>0 ? args[0] : "/tmp";
        PrintWriter fo = new PrintWriter(new BufferedWriter(new FileWriter(dir + "/functions.tsv")));
        FunctionIterator it = currentProgram.getFunctionManager().getFunctions(true);
        int n=0;
        while (it.hasNext()) {
            Function f = it.next();
            String cc = f.getCallingConvention() != null ? f.getCallingConvention().getName() : "?";
            fo.println(f.getEntryPoint() + "\t" + f.getName() + "\t" + f.getBody().getNumAddresses() + "\t" + cc);
            n++;
        }
        fo.close();
        println("FUNCcount=" + n);
        PrintWriter so = new PrintWriter(new BufferedWriter(new FileWriter(dir + "/strings.tsv")));
        DataIterator dit = currentProgram.getListing().getDefinedData(true);
        int m=0;
        while (dit.hasNext())storeString(dit.next(), so);
        so.close();
        println("STRcount done");
    }
    void storeString(Data d, PrintWriter so) throws Exception {
        // only string-like data types handled by caller below via instance check is messy; print all with string value
        Object v = d.getValue();
        if (v instanceof String) {
            String s = (String) v;
            if (s.length() >= 2) so.println(d.getAddress() + "\t" + s.replace("\n","\\n").replace("\t","\\t"));
        }
        // components recursion omitted (API varies by Ghidra version)
    }
}
