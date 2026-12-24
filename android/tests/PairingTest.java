package app.surco.player;
public final class PairingTest {
  static String repeat(String x,int n){return String.join("",java.util.Collections.nCopies(n,x));}
  public static void main(String[] args) throws Exception {
    String suffix="|cuenta-1234567890abcdef1234567890abcdef";
    String prefix="surco-pc2|"+repeat("a",64)+"|https://example.org/|"+repeat("b",48)+"|"+repeat("c",64);
    char[] password="Clave de prueba".toCharArray();
    String result=Pairing.account(prefix+suffix,"José",password);
    if(!result.equals(prefix+"|2dd41a4734412520cc8b5ac9adffe91085388da9ebfc3ec5"))throw new AssertionError("Incompatible con el servidor");
    for(char c:password)if(c!=0)throw new AssertionError("Contraseña sin borrar");
    String local="https://192.168.1.45:8912/#surco="+repeat("c",64)+".1234567890abcdef1234567890abcdef";
    String a=Pairing.account(local,"José","Clave de prueba".toCharArray());
    if(!a.startsWith("surco-pc1|https://192.168.1.45:8912|"))throw new AssertionError("HTTPS local");
    if(!a.endsWith("|2dd41a4734412520cc8b5ac9adffe91085388da9ebfc3ec5"))throw new AssertionError("HTTPS incompatible");
    for(String invalid:new String[]{"https://example.org/#surco=x.y","http://192.168.1.45:8912/#surco=x.y",prefix+"|cuenta-short"}){
      boolean rejected=false;try{Pairing.account(invalid,"José","Clave de prueba".toCharArray());}catch(Exception e){rejected=true;}
      if(!rejected)throw new AssertionError("Dirección inválida admitida");
    }
    System.out.println("Acceso Android compatible con los vectores de prueba del servidor.");
  }
}
