import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.symbol.Reference;
import ghidra.program.model.listing.Function;

public class XrefTo extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        long va = Long.decode(args[0]);
        Address addr = toAddr(va);
        for (Reference ref : getReferencesTo(addr)) {
            Address from = ref.getFromAddress();
            Function fn = getFunctionContaining(from);
            println("REF from=" + from + " type=" + ref.getReferenceType() + " func=" + (fn != null ? fn.getName() + " @" + fn.getEntryPoint() : "none"));
        }
    }
}
